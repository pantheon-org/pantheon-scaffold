//! The rulesets under `.github/rulesets` are inert files, imported by hand. This test keeps them parseable and keeps `protect-main.json`'s required
//! checks in step with the job names of `.github/workflows`: a renamed job must be renamed in the ruleset too, or a pull request waits for a check
//! that never reports.

use scaffold_core::paths::WORKFLOWS_DIR;
use scaffold_core::workflow_path;
use std::collections::BTreeSet;
use std::process::Command;

use regex::Regex;

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, asset_path, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

fn ruleset(name: &str) -> Value {
    let path = root().join(".github/rulesets").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn rule_types(ruleset: &Value) -> Vec<String> {
    ruleset["rules"]
        .as_array()
        .expect("a ruleset has rules")
        .iter()
        .map(|r| r["type"].as_str().expect("a rule has a type").to_owned())
        .collect()
}

/// The job names of every workflow, which are the status check names a required check matches. A reusable workflow's check is named after the
/// caller job, so the caller's `name` is the one a ruleset must carry.
fn job_names() -> BTreeSet<String> {
    let dir = root().join(WORKFLOWS_DIR);
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(&dir)
        .expect("the workflows folder")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let doc = parse_yaml(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (id, job) in doc["jobs"].as_object().expect("a workflow has jobs") {
            names.insert(job["name"].as_str().unwrap_or(id).to_owned());
        }
    }
    names
}

#[test]
fn the_readme_lists_every_ruleset() {
    let readme = std::fs::read_to_string(root().join(".github/rulesets/README.md")).unwrap();
    for file in [
        "protect-main.json",
        "protect-all-tags.json",
        "protect-adoption-data.json",
    ] {
        assert!(readme.contains(file), "{file} is not in the README");
    }
}

/// The contexts `protect-main.json` requires, in the order of the file.
fn required_contexts() -> Vec<String> {
    ruleset("protect-main.json")["rules"]
        .as_array()
        .expect("a ruleset has rules")
        .iter()
        .find(|r| r["type"] == "required_status_checks")
        .expect("the ruleset requires checks")["parameters"]["required_status_checks"]
        .as_array()
        .expect("a list of checks")
        .iter()
        .map(|c| c["context"].as_str().expect("a context").to_owned())
        .collect()
}

#[test]
fn the_readme_table_lists_exactly_the_required_checks() {
    let readme = read(".github/rulesets/README.md");
    let listed: Vec<String> = readme
        .lines()
        .skip_while(|line| !line.starts_with("| Required check |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            let cell = line.split('|').nth(1).expect("a first column");
            cell.trim().trim_matches('`').to_owned()
        })
        .collect();
    assert_eq!(
        listed,
        required_contexts(),
        "the \"Required check\" table of .github/rulesets/README.md and protect-main.json differ"
    );
}

#[test]
fn protect_main_needs_a_pull_request_with_the_checks_the_workflows_produce() {
    let doc = ruleset("protect-main.json");
    assert_eq!(doc["target"], "branch");
    assert_eq!(
        doc["conditions"]["ref_name"]["include"],
        json!(["~DEFAULT_BRANCH"])
    );
    let types = rule_types(&doc);
    for wanted in [
        "deletion",
        "non_fast_forward",
        "pull_request",
        "required_status_checks",
    ] {
        assert!(types.contains(&wanted.to_owned()), "{wanted}: {types:?}");
    }

    let pull_request = doc["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["type"] == "pull_request")
        .unwrap();
    assert_eq!(
        pull_request["parameters"]["allowed_merge_methods"],
        json!(["squash"]),
        "the repository squash-merges"
    );

    let checks = doc["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["type"] == "required_status_checks")
        .unwrap();
    assert_eq!(
        checks["parameters"]["strict_required_status_checks_policy"], true,
        "a pull request must be up to date, which is what pr-auto-rebase keeps true"
    );
    let contexts = required_contexts();
    let mut unique = contexts.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique, contexts, "a check is listed twice");
    let mut names = job_names();
    // A commit status, not a job: agent-policy-gate.sh posts it on the pull request's head (ADR-0077).
    let gate = read(".github/scripts/agent-policy-gate.sh");
    assert!(
        gate.contains("context=\"Agent Policy\""),
        "the gate posts it"
    );
    names.insert("Agent Policy".to_owned());
    for context in &contexts {
        assert!(
            names.contains(context),
            "\"{context}\" is required but no workflow has a job with that name; a renamed job must be renamed in protect-main.json too"
        );
    }
}

#[test]
fn protect_all_tags_restricts_creation_update_and_deletion() {
    let doc = ruleset("protect-all-tags.json");
    assert_eq!(doc["target"], "tag");
    assert_eq!(doc["conditions"]["ref_name"]["include"], json!(["~ALL"]));
    let types = rule_types(&doc);
    for wanted in ["creation", "update", "deletion"] {
        assert!(types.contains(&wanted.to_owned()), "{wanted}: {types:?}");
    }
    assert_eq!(
        doc["bypass_actors"],
        json!([]),
        "the release App is added by hand after the import; its actor id is not portable"
    );
}

#[test]
fn protect_adoption_data_forbids_deleting_and_force_pushing_the_branch_and_nothing_else() {
    let doc = ruleset("protect-adoption-data.json");
    assert_eq!(doc["target"], "branch");
    assert_eq!(
        doc["conditions"]["ref_name"]["include"],
        json!(["refs/heads/adoption-data"])
    );
    let mut types = rule_types(&doc);
    types.sort();
    // No `creation` rule: the receiver creates the branch when it is missing. No `update` rule: it adds commits.
    assert_eq!(types, ["deletion", "non_fast_forward"]);
    assert_eq!(doc["bypass_actors"], json!([]));
}

// --- The rendered builtin ---------------------------------------------------------------------------------------------------------------

const WORKFLOW: &str = workflow_path!("repo-rulesets.yml");
const SCRIPT: &str = ".github/scripts/check-rulesets.sh";

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("rulesets.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

/// The render with `options.rulesets = true`, done once; the workflow and the script are what the tests read.
fn on() -> &'static Value {
    use std::sync::LazyLock;
    static CONTRACT: LazyLock<Value> = LazyLock::new(|| render("rulesets = true"));
    &CONTRACT
}

fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, WORKFLOW)).expect("the workflow parses")
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

fn error_of(options: &str) -> String {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("rulesets.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).expect_err("the options are not valid")
}

#[test]
fn the_default_renders_neither_the_workflow_nor_its_script() {
    let contract = render("");
    assert!(!has_file(&contract, WORKFLOW));
    assert!(!has_file(&contract, SCRIPT));
}

#[test]
fn rulesets_on_renders_the_workflow_and_the_executable_script() {
    let contract = on();
    assert!(has_file(contract, WORKFLOW));
    assert!(has_file(contract, SCRIPT));
    assert_eq!(
        content(contract, SCRIPT),
        read(&asset_path("check-rulesets.sh"))
    );
    assert_eq!(mode(contract, SCRIPT), "0755");
    let steps = workflow(contract)["jobs"]["rulesets"]["steps"].clone();
    assert!(
        steps[0]["uses"]
            .as_str()
            .unwrap()
            .starts_with("actions/checkout@")
    );
}

#[test]
fn it_runs_on_main_weekly_and_by_hand_with_a_read_only_token() {
    let workflow = workflow(on());
    let mut keys: Vec<&str> = workflow["on"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["push", "schedule", "workflow_dispatch"]);
    assert_eq!(workflow["on"]["push"], json!({ "branches": ["main"] }));
    assert_eq!(
        workflow["on"]["schedule"],
        json!([{ "cron": "31 5 * * 1" }])
    );
    assert_eq!(workflow["on"]["workflow_dispatch"], json!({}));
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
}

#[test]
fn the_job_checks_out_without_credentials_and_gives_the_script_the_secret() {
    let workflow = workflow(on());
    let job = &workflow["jobs"]["rulesets"];
    assert_eq!(job["name"], "Repository rulesets");
    assert_eq!(job["runs-on"], "ubuntu-24.04");
    assert_eq!(job["timeout-minutes"], 5);
    let steps = job["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["with"], json!({ "persist-credentials": false }));
    assert_eq!(steps[1]["run"], "bash .github/scripts/check-rulesets.sh");
    assert_eq!(
        steps[1]["env"],
        json!({ "GH_TOKEN": "${{ secrets.RULESET_READ_TOKEN }}" })
    );
}

#[test]
fn the_workflow_passes_actionlint() {
    let contract = on();
    let report = actionlint(&[(WORKFLOW, content(contract, WORKFLOW))]);
    assert_eq!(report, "");
}

#[test]
fn the_option_with_the_builtin_left_out_fails_and_names_both() {
    let message = error_of("rulesets = true; without { \"rulesets\" }");
    assert!(
        message.contains("options.rulesets is true but options.without leaves out \"rulesets\""),
        "{message}"
    );
}

// --- The comparing script, against a fake `gh` ------------------------------------------------------------------------------------------

const MAIN_FILE: &str = r#"{
  "name": "Protect main",
  "target": "branch",
  "enforcement": "active",
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    { "type": "required_status_checks", "parameters": { "required_status_checks": [
      { "context": "Cargo Deny" }, { "context": "Shell tests" }
    ] } }
  ]
}"#;

const TAGS_FILE: &str = r#"{
  "name": "Protect all tags",
  "target": "tag",
  "enforcement": "active",
  "rules": [ { "type": "creation" }, { "type": "update" }, { "type": "deletion" } ]
}"#;

fn main_live() -> Value {
    json!({
        "name": "Protect main",
        "target": "branch",
        "enforcement": "active",
        "rules": [
            { "type": "deletion" },
            { "type": "non_fast_forward" },
            { "type": "required_status_checks", "parameters": { "required_status_checks": [
                { "context": "Cargo Deny" }, { "context": "Shell tests" }
            ] } }
        ]
    })
}

fn tags_live() -> Value {
    json!({
        "name": "Protect all tags",
        "target": "tag",
        "enforcement": "active",
        "rules": [ { "type": "creation" }, { "type": "update" }, { "type": "deletion" } ]
    })
}

/// `gh api` answers the rulesets list and the detail of each ruleset from `$FAKE_DIR`, and logs every call.
const FAKE_GH: &str = r##"#!/usr/bin/env bash
echo "$*" >> "$FAKE_DIR/calls.log"
case "$*" in
  "api repos/pantheon-org/example/rulesets") cat "$FAKE_DIR/list.json" ;;
  "api repos/pantheon-org/example/rulesets/1") cat "$FAKE_DIR/main-live.json" ;;
  "api repos/pantheon-org/example/rulesets/2") cat "$FAKE_DIR/tags-live.json" ;;
  *) echo "unexpected gh call: $*" >&2; exit 9 ;;
esac
"##;

/// A scratch directory with the script, the two ruleset files, the live answers and a fake `gh`.
struct Scratch {
    dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("rulesets")).unwrap();
        std::fs::write(root.join("rulesets/protect-main.json"), MAIN_FILE).unwrap();
        std::fs::write(root.join("rulesets/protect-all-tags.json"), TAGS_FILE).unwrap();
        std::fs::write(root.join("check-rulesets.sh"), content(on(), SCRIPT)).unwrap();
        std::fs::create_dir(root.join("bin")).unwrap();
        let gh = root.join("bin/gh");
        std::fs::write(&gh, FAKE_GH).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(
            root.join("list.json"),
            json!([{ "id": 1, "name": "Protect main" }, { "id": 2, "name": "Protect all tags" }])
                .to_string(),
        )
        .unwrap();
        std::fs::write(root.join("main-live.json"), main_live().to_string()).unwrap();
        std::fs::write(root.join("tags-live.json"), tags_live().to_string()).unwrap();
        std::fs::write(root.join("summary.md"), "").unwrap();
        Scratch { dir }
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.dir.path().join(name), text).unwrap();
    }

    fn run(&self, token: Option<&str>) -> (i32, String, String) {
        let mut command = Command::new("bash");
        command
            .arg("check-rulesets.sh")
            .arg("rulesets")
            .current_dir(self.dir.path())
            .env_clear()
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.dir.path().join("bin").display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .env("GH_REPO", "pantheon-org/example")
            .env("FAKE_DIR", self.dir.path())
            .env("GITHUB_STEP_SUMMARY", self.dir.path().join("summary.md"));
        if let Some(token) = token {
            command.env("GH_TOKEN", token);
        }
        let out = command.output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn summary(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("summary.md")).unwrap()
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

#[test]
fn a_required_check_in_a_path_filtered_workflow_is_a_warning_naming_the_workflow_and_option() {
    let scratch = Scratch::new();
    std::fs::create_dir_all(scratch.dir.path().join("workflows")).unwrap();
    scratch.write(
        "workflows/scan-cargo-deny.yml",
        r#"name: Cargo Deny
'on':
  pull_request:
    branches: [main]
    paths:
      - Cargo.toml
jobs:
  cargo-deny:
    name: Cargo Deny
    runs-on: ubuntu-latest
    steps: []
"#,
    );
    let (code, out, _) = scratch.run(Some("token"));
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(
            "::warning::required check \"Cargo Deny\" in rulesets/protect-main.json comes from workflows/scan-cargo-deny.yml, which is path-filtered on pull requests: set options.alwaysRun { \"cargo-deny\" } in the scaffold config and re-render, or remove the paths filter"
        ),
        "{out}"
    );
}

#[test]
fn a_matching_live_ruleset_is_reported_and_nothing_warns() {
    let scratch = Scratch::new();
    let (code, out, _) = scratch.run(Some("token"));
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("::warning::"), "{out}");
    assert!(
        out.contains("2 ruleset file(s) checked: 2 match the live rulesets"),
        "{out}"
    );
    assert!(
        scratch
            .summary()
            .contains("All 2 rulesets match the live repository rulesets.")
    );
    assert!(
        scratch
            .summary()
            .contains("| Protect main | matches | none |")
    );
}

#[test]
fn target_enforcement_rule_types_and_required_checks_are_each_a_warning() {
    let scratch = Scratch::new();
    let mut live = main_live();
    live["target"] = json!("tag");
    live["enforcement"] = json!("evaluate");
    live["rules"] = json!([
        { "type": "deletion" },
        { "type": "non_fast_forward" },
        { "type": "pull_request" },
        { "type": "required_status_checks", "parameters": { "required_status_checks": [
            { "context": "Cargo Deny" }
        ] } }
    ]);
    scratch.write("main-live.json", &live.to_string());
    let (code, out, _) = scratch.run(Some("token"));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(
        "::warning::ruleset \"Protect main\": target is \"tag\" in the live ruleset and \"branch\" in protect-main.json"
    ), "{out}");
    assert!(out.contains(
        "::warning::ruleset \"Protect main\": enforcement is \"evaluate\" in the live ruleset and \"active\" in protect-main.json"
    ), "{out}");
    assert!(out.contains(
        "::warning::ruleset \"Protect main\": rule types differ: the file has [deletion,non_fast_forward,required_status_checks], the live ruleset has [deletion,non_fast_forward,pull_request,required_status_checks]"
    ), "{out}");
    assert!(out.contains(
        "::warning::ruleset \"Protect main\": required checks differ: the file has [Cargo Deny,Shell tests], the live ruleset has [Cargo Deny]"
    ), "{out}");
    assert!(out.contains("1 match the live rulesets, 1 differ"));
    assert!(scratch.summary().contains("| Protect main | differs |"));
}

#[test]
fn a_ruleset_that_is_not_applied_is_a_warning() {
    let scratch = Scratch::new();
    scratch.write("list.json", "[]");
    let (code, out, _) = scratch.run(Some("token"));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(
        "::warning::ruleset \"Protect main\" (protect-main.json) is not applied: the live repository has no ruleset with that name"
    ), "{out}");
    assert!(
        out.contains("0 match the live rulesets, 0 differ, 2 are not applied"),
        "{out}"
    );
    assert!(scratch.summary().contains("| Protect main | not applied |"));
}

#[test]
fn without_the_token_it_warns_once_validates_the_files_and_makes_no_call() {
    let scratch = Scratch::new();
    let (code, out, _) = scratch.run(None);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out.matches("cannot check the live rulesets").count(),
        1,
        "{out}"
    );
    assert!(
        out.contains("the RULESET_READ_TOKEN secret is not set"),
        "{out}"
    );
    assert!(
        out.contains("2 ruleset file(s) validated; the live comparison was skipped"),
        "{out}"
    );
    assert!(scratch.calls().is_empty(), "{:?}", scratch.calls());
    assert!(scratch.summary().contains("| Protect main | validated |"));
    assert!(scratch.summary().contains("RULESET_READ_TOKEN"));
}

#[test]
fn a_file_that_is_not_a_ruleset_is_a_warning_and_the_rest_are_checked() {
    let scratch = Scratch::new();
    scratch.write("rulesets/broken.json", "not json");
    let (code, out, _) = scratch.run(Some("token"));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(
        "::warning::ruleset file broken.json is not a ruleset: it must be a JSON object with name, target, enforcement and rules"
    ), "{out}");
    assert!(
        out.contains("2 match the live rulesets, 0 differ, 0 are not applied, 1 are not a ruleset"),
        "{out}"
    );
    assert!(scratch.summary().contains("| broken.json | invalid |"));
}

// ADR-0084: the warning tells a consumer which key to set, and the script only has the file name to go on.
#[test]
fn the_script_reads_the_workflow_key_back_from_every_grouped_file_name() {
    let script = read("pkl/Builtins/rulesets/assets/check-rulesets.sh");
    let from = script
        .find("workflow_key() {")
        .expect("the function is there");
    let to = from + script[from..].find("\n}\n").expect("it ends") + 3;
    let function = &script[from..to];
    let table = read("pkl/WorkflowNames.pkl");
    let entry = Regex::new(r#""([^"]+)", new Entry \{ file = "([^"]+)""#).unwrap();
    let mut seen = 0;
    for found in entry.captures_iter(&table) {
        let out = std::process::Command::new("bash")
            .arg("-c")
            .arg(format!("{function}workflow_key \"$1\""))
            .arg("bash")
            .arg(&found[2])
            .output()
            .expect("bash runs");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), &found[1]);
        seen += 1;
    }
    assert_eq!(seen, 47);
}
