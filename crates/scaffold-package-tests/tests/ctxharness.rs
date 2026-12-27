//! The ctxharness builtin (issue #239): an advisory report of agent-doc drift. ctxharness runs the assertions in the seeded `.ctxharness.yml`,
//! and the report goes to the job summary and one pull request comment, updated in place. These tests fix the shape of the workflow, so a
//! trigger, permission, pin or guard cannot move without a test failing, and check that it can never fail the build.
//! pkl/Builtins/ctxharness/tests/ctxharness-report.bats covers the script.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, file, mode, paths, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("ci-agent-docs.yml");
const SCRIPT: &str = ".github/scripts/ctxharness-report.sh";
const ISSUES_SCRIPT: &str = ".github/scripts/ctxharness-file-issues.sh";
const SEED: &str = ".github/ctxharness.yml";
const IGNORE: &str = ".github/ctxharness-ignore";

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; checksSummary = false; {options}; workflowLayout {{ [\"analysis\"] = \"separate\" }} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("ctxharness.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, WORKFLOW)).expect("the workflow parses")
}

fn steps(job: &Value) -> &Vec<Value> {
    job["steps"].as_array().expect("a job has steps")
}

fn step<'a>(job: &'a Value, name: &str) -> &'a Value {
    steps(job)
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("a step named {name}"))
}

/// ctxharness's pin in Tools.pkl, so a test does not repeat it.
fn pin() -> String {
    let text = read("pkl/Tools.pkl");
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("const ctxharness: String ="))
        .expect("Tools.pkl pins ctxharness");
    line.split('"').nth(1).expect("a quoted value").to_owned()
}

#[test]
fn every_repository_gets_the_workflow_the_script_and_the_two_seeds() {
    let contract = render("");
    let got = paths(&contract);
    for path in [WORKFLOW, SCRIPT, SEED, IGNORE] {
        assert!(got.iter().any(|p| p == path), "{path}");
    }
    assert_eq!(mode(&contract, SCRIPT), "0755");
    assert_eq!(file(&contract, SEED)["class"], "seed");
    assert_eq!(file(&contract, IGNORE)["class"], "seed");
}

#[test]
fn leaving_ctxharness_out_renders_none_of_it() {
    let got = paths(&render(r#"without { "ctxharness" }"#));
    assert!(
        !got.iter()
            .any(|p| p == WORKFLOW || p == SCRIPT || p == SEED),
        "{got:?}"
    );
}

#[test]
fn the_config_seed_lists_both_agent_docs_and_names_the_pinned_version() {
    let contract = render("");
    let text = content(&contract, SEED);
    assert!(
        text.contains(&format!("(ctxharness {})", pin())),
        "the seed names the version that reads it"
    );
    let parsed = parse_yaml(text).expect("the seed parses");
    assert_eq!(parsed["version"], 1);
    assert_eq!(
        parsed["files"]["include"],
        json!(["AGENTS.md", "CLAUDE.md"])
    );
    let assertions = parsed["assertions"].as_array().expect("assertions");
    assert!(!assertions.is_empty(), "ctxharness refuses an empty list");
}

#[test]
fn it_runs_on_pull_requests_and_pushes_to_main_and_may_write_only_pull_request_comments_and_issues()
{
    let workflow = workflow(&render(""));
    let mut keys: Vec<&str> = workflow["on"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["pull_request", "push"]);
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    let job = &workflow["jobs"]["ctxharness"];
    assert_eq!(job["name"], "ctxharness");
    assert_eq!(job["permissions"], json!({ "contents": "read" }));
    let report = &workflow["jobs"]["ctxharness-report"];
    assert_eq!(
        report["permissions"],
        json!({ "contents": "read", "pull-requests": "write", "issues": "write" })
    );
    for job in [job, report] {
        assert_eq!(steps(job)[0]["with"]["persist-credentials"], false);
    }
}

#[test]
fn the_check_runs_the_pinned_version_through_the_script_and_cannot_fail_the_build() {
    let workflow = workflow(&render(""));
    let job = &workflow["jobs"]["ctxharness"];
    let check = step(job, "Check the agent docs");
    assert_eq!(check["run"], format!("bash {SCRIPT} comment.md"));
    assert_eq!(check["env"]["CTXHARNESS_VERSION"], pin());
    for s in steps(&workflow["jobs"]["ctxharness-report"]) {
        if s["uses"]
            .as_str()
            .is_some_and(|u| u.starts_with("peter-evans/"))
        {
            assert_eq!(s["continue-on-error"], true, "{s}");
        }
    }
    let script = read(&format!(
        "pkl/Builtins/ctxharness/assets/{}",
        "ctxharness-report.sh"
    ));
    assert!(
        script.trim_end().ends_with("exit 0"),
        "the script always exits 0"
    );
}

#[test]
fn the_comment_goes_only_to_a_pull_request_whose_token_can_write_it_and_is_updated_in_place() {
    let workflow = workflow(&render(""));
    let job = &workflow["jobs"]["ctxharness-report"];
    for name in [
        "Find the agent docs comment",
        "Post or update the agent docs comment",
    ] {
        let guard = step(job, name)["if"].as_str().unwrap();
        assert!(guard.starts_with("!cancelled() && "), "{name}");
        assert!(
            guard.contains("github.event.pull_request.head.repo.fork == false"),
            "{name}"
        );
        assert!(
            guard.contains("github.actor != 'dependabot[bot]'"),
            "{name}"
        );
    }
    assert_eq!(
        step(job, "Find the agent docs comment")["with"]["body-includes"],
        "<!-- ctxharness-report -->"
    );
    assert_eq!(
        step(job, "Post or update the agent docs comment")["with"]["edit-mode"],
        "replace"
    );
    assert!(
        step(job, "Say why there is no comment")["if"]
            .as_str()
            .unwrap()
            .contains("github.event.pull_request.user.login == 'dependabot[bot]'")
    );
}

#[test]
fn the_rendered_workflow_passes_actionlint() {
    let contract = render("");
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}

#[test]
fn drift_is_filed_as_issues_on_a_push_and_on_a_pull_request_whose_token_can_write() {
    let contract = render("");
    assert_eq!(mode(&contract, ISSUES_SCRIPT), "0755");
    let workflow = workflow(&contract);
    let job = &workflow["jobs"]["ctxharness"];
    let report = step(job, "Check the agent docs");
    assert_eq!(report["env"]["CTXHARNESS_STATE_DIR"], "ctxharness-state");
    let job = &workflow["jobs"]["ctxharness-report"];
    let file = step(job, "File issues for agent-doc drift");
    assert_eq!(
        file["run"],
        format!("bash {ISSUES_SCRIPT} \"$RUNNER_TEMP/ctxharness-report/ctxharness-state\"")
    );
    assert_eq!(
        file["continue-on-error"], true,
        "filing never fails a build"
    );
    assert_eq!(file["env"]["GH_TOKEN"], "${{ github.token }}");
    assert_eq!(
        file["env"]["MODE"],
        "${{ github.event_name == 'push' && 'main' || 'pr' }}"
    );
    let guard = file["if"].as_str().unwrap();
    assert!(guard.starts_with("!cancelled() && "));
    assert!(guard.contains("github.event_name == 'push'"));
    assert!(guard.contains("github.event.pull_request.head.repo.fork == false"));
    assert!(guard.contains("github.actor != 'dependabot[bot]'"));
    assert!(
        step(job, "Say why there is no comment")["run"]
            .as_str()
            .unwrap()
            .contains("No agent docs comment or issue")
    );
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}

#[test]
fn turning_the_issues_off_renders_the_workflow_and_files_as_they_were() {
    let contract = render("ctxharnessIssues = false");
    assert!(
        !paths(&contract).iter().any(|p| p == ISSUES_SCRIPT),
        "no script"
    );
    let workflow = workflow(&contract);
    let job = &workflow["jobs"]["ctxharness-report"];
    assert_eq!(
        job["permissions"],
        json!({ "contents": "read", "pull-requests": "write" })
    );
    assert!(
        !steps(job)
            .iter()
            .any(|s| s["name"] == "File issues for agent-doc drift")
    );
    assert!(step(&workflow["jobs"]["ctxharness"], "Check the agent docs")["env"]["CTXHARNESS_STATE_DIR"].is_null());
    assert!(
        step(job, "Say why there is no comment")["run"]
            .as_str()
            .unwrap()
            .contains("No agent docs comment:")
    );
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}
