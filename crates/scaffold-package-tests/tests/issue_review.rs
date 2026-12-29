//! The `issue-review` builtin (#684, ADR-0060): the workflow that reviews a new issue and sets its Readiness field, its three scripts and the
//! review checklist. Off by default (`options.issueReview`), because it sends issue text to a model provider and writes to the tracker. The model
//! job holds no GitHub token in its model step and no write permission; the apply job holds `issues: write` and no provider key.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const WORKFLOW: &str = workflow_path!("repo-issue-review.yml");
const BACKLOG: &str = workflow_path!("repo-backlog-issue.yml");
const ON: &str = r#"issueReview = new IssueReview { model = "opencode-go/deepseek-v4.1-flash"; fieldId = 51745934 }"#;

fn config(options: &str, files: bool) -> String {
    let files = if files {
        "files { ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }\n"
    } else {
        ""
    };
    format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n{files}",
        root = root().to_string_lossy()
    )
}

fn render(options: &str) -> Value {
    let dir = temp_dir();
    let path = dir.path().join("issue-review.pkl");
    std::fs::write(&path, config(options, true)).unwrap();
    eval(&path).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn error_of(options: &str) -> String {
    let dir = temp_dir();
    let path = dir.path().join("issue-review.pkl");
    std::fs::write(&path, config(options, false)).unwrap();
    eval(&path).expect_err("the options are not valid")
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, WORKFLOW)).expect("the workflow parses")
}

fn step<'a>(job: &'a Value, name: &str) -> &'a Value {
    job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"].as_str().is_some_and(|n| n.starts_with(name)))
        .unwrap_or_else(|| panic!("no step {name:?}"))
}

#[test]
fn the_default_renders_nothing() {
    let contract = render("");
    for path in [
        WORKFLOW,
        ".github/scripts/issue-review-prompt.sh",
        ".github/scripts/issue-review-model.sh",
        ".github/scripts/issue-review-apply.sh",
        ".github/issue-review-checklist.md",
    ] {
        assert!(!has_file(&contract, path), "{path} is rendered by default");
    }
    assert!(!content(&contract, ".github/labels.txt").contains("needs-human"));
}

#[test]
fn the_option_renders_the_scripts_and_the_checklist_verbatim_and_the_label() {
    let contract = render(ON);
    for (path, asset) in [
        (
            ".github/scripts/issue-review-prompt.sh",
            "issue-review-prompt.sh",
        ),
        (
            ".github/scripts/issue-review-model.sh",
            "issue-review-model.sh",
        ),
        (
            ".github/scripts/issue-review-apply.sh",
            "issue-review-apply.sh",
        ),
        (
            ".github/issue-review-checklist.md",
            "issue-review-checklist.md",
        ),
    ] {
        let source =
            std::fs::read_to_string(root().join("pkl/Builtins/issue-review/assets").join(asset))
                .unwrap();
        assert_eq!(content(&contract, path), source, "{path}");
    }
    assert!(content(&contract, ".github/labels.txt").contains("needs-human|"));
}

#[test]
fn it_runs_on_new_and_reopened_issues_and_by_hand_one_issue_at_a_time() {
    let workflow = workflow(&render(ON));
    assert_eq!(
        workflow["on"]["issues"]["types"],
        json!(["opened", "reopened"])
    );
    assert_eq!(
        workflow["on"]["workflow_dispatch"]["inputs"]["issue"]["type"],
        "number"
    );
    assert!(
        workflow["on"].get("pull_request_target").is_none(),
        "no trigger runs with a fork's code"
    );
    assert_eq!(workflow["permissions"], json!({}));
    assert_eq!(workflow["concurrency"]["cancel-in-progress"], false);
}

#[test]
fn the_model_step_holds_only_the_provider_key_and_the_review_job_cannot_write() {
    let workflow = workflow(&render(ON));
    let review = &workflow["jobs"]["review"];
    assert_eq!(
        review["permissions"],
        json!({ "contents": "read", "issues": "read" })
    );
    let model = step(review, "Run the model");
    let env = model["env"].as_object().unwrap();
    let mut names: Vec<&str> = env.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["CONFIG", "MODEL", "OPENCODE_API_KEY"]);
    assert!(
        !model["run"].as_str().unwrap().contains("github.token"),
        "the model step must not reach a GitHub token"
    );
    let config: Value = serde_json::from_str(env["CONFIG"].as_str().unwrap()).unwrap();
    assert_eq!(config["permission"], json!({ "*": "deny" }), "no tool");
    assert_eq!(config["plugin"], json!([]));
    let checkout = &review["steps"][0];
    assert_eq!(checkout["with"]["persist-credentials"], false);
}

#[test]
fn the_apply_job_writes_issues_and_never_sees_the_provider_key() {
    let contract = render(ON);
    let workflow = workflow(&contract);
    let apply = &workflow["jobs"]["apply"];
    assert_eq!(
        apply["permissions"],
        json!({ "contents": "read", "issues": "write" })
    );
    assert!(
        !serde_json::to_string(apply).unwrap().contains("secrets."),
        "the apply job reads no secret"
    );
    let env = &step(apply, "Comment, set the Status")["env"];
    assert_eq!(env["FIELD_ID"], "51745934");
    assert_eq!(env["ENCODED"], "${{ needs.review.outputs.verdict }}");
}

const FALLBACK: &str = r#"issueReview = new IssueReview { model = "opencode-go/deepseek-v4.1-flash"; fallbackModel = "opencode/deepseek-v4.1-flash-free" }"#;

const PRIMARY: &str = "opencode-go/deepseek-v4.1-flash";
const FREE: &str = "opencode/deepseek-v4.1-flash-free";
const MODEL_SCRIPT: &str = ".github/scripts/issue-review-model.sh";

/// What one run of the model step did: whether it passed, the models it called, the step output it wrote and what it printed.
struct ModelRun {
    passed: bool,
    calls: Vec<String>,
    output: String,
    log: String,
    /// The verdict file of the last run.
    verdict: String,
}

/// Runs the rendered model step, with the rendered script, and an `opencode` that refuses with a usage limit for every model named in
/// `limited` and fails for another reason for every model named in `broken`.
fn run_model_step(options: &str, limited: &str, broken: &str) -> ModelRun {
    let contract = render(options);
    let workflow = workflow(&contract);
    let model = step(&workflow["jobs"]["review"], "Run the model");
    let dir = temp_dir();
    let at = |name: &str| dir.path().join(name);
    std::fs::create_dir_all(at(".github/scripts")).unwrap();
    std::fs::write(at(MODEL_SCRIPT), content(&contract, MODEL_SCRIPT)).unwrap();
    std::fs::write(
        at("opencode"),
        "#!/bin/sh\necho \"$3\" >> \"$CALLS\"\necho \"from $3\"\ncase \" $LIMITED \" in *\" $3 \"*) echo 'Error: Free usage limit reached.' >&2; exit 1 ;; esac\ncase \" $BROKEN \" in *\" $3 \"*) echo 'Error: no such model' >&2; exit 1 ;; esac\n",
    )
    .unwrap();
    std::fs::set_permissions(at("opencode"), Permissions::from_mode(0o755)).unwrap();
    let mut command = Command::new("bash");
    for (name, value) in model["env"].as_object().unwrap() {
        command.env(name, value.as_str().unwrap());
    }
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap()
    );
    let done = command
        .args(["-e", "-c", model["run"].as_str().unwrap()])
        .current_dir(dir.path())
        .env("PATH", path)
        .env("RUNNER_TEMP", dir.path())
        .env("GITHUB_OUTPUT", at("output"))
        .env("GITHUB_STEP_SUMMARY", at("summary"))
        .env("CALLS", at("calls"))
        .env("LIMITED", limited)
        .env("BROKEN", broken)
        .output()
        .unwrap();
    let read = |name: &str| std::fs::read_to_string(at(name)).unwrap_or_default();
    ModelRun {
        passed: done.status.success(),
        calls: read("calls").lines().map(str::to_owned).collect(),
        output: read("output"),
        log: String::from_utf8_lossy(&done.stdout).into_owned(),
        verdict: read("review/verdict.txt").trim().to_owned(),
    }
}

#[test]
fn a_primary_model_that_answers_is_the_only_one_called() {
    let run = run_model_step(FALLBACK, "", "");
    assert!(run.passed);
    assert_eq!(run.calls, [PRIMARY]);
    assert!(run.output.starts_with("verdict="), "{}", run.output);
    assert_eq!(run.verdict, format!("from {PRIMARY}"));
}

#[test]
fn the_fallback_model_answers_when_the_primary_fails() {
    let run = run_model_step(FALLBACK, "", PRIMARY);
    assert!(run.passed);
    assert_eq!(run.calls, [PRIMARY, FREE]);
    assert!(run.output.starts_with("verdict="), "{}", run.output);
    assert_eq!(run.verdict, format!("from {FREE}"));
}

#[test]
fn every_model_at_its_usage_limit_passes_with_a_notice_and_no_verdict() {
    let run = run_model_step(FALLBACK, &format!("{PRIMARY} {FREE}"), "");
    assert!(run.passed);
    assert_eq!(run.calls, [PRIMARY, FREE]);
    assert_eq!(run.output, "", "no verdict, so the apply job is skipped");
    assert!(
        run.log.contains("::notice::Issue review skipped"),
        "{}",
        run.log
    );
}

#[test]
fn the_step_fails_when_a_model_fails_for_another_reason() {
    for (limited, broken) in [
        (PRIMARY.to_owned(), FREE),
        (FREE.to_owned(), PRIMARY),
        (
            String::new(),
            "opencode-go/deepseek-v4.1-flash opencode/deepseek-v4.1-flash-free",
        ),
    ] {
        let run = run_model_step(FALLBACK, &limited, broken);
        assert!(!run.passed, "{limited} / {broken}");
        assert_eq!(run.calls, [PRIMARY, FREE]);
        assert_eq!(run.output, "");
        assert!(!run.log.contains("::notice::"), "{}", run.log);
    }
}

#[test]
fn without_a_fallback_model_the_step_calls_one_model_and_names_no_other() {
    let run = run_model_step(ON, "", PRIMARY);
    assert!(!run.passed);
    assert_eq!(run.calls, [PRIMARY]);
    let workflow = workflow(&render(ON));
    let model = step(&workflow["jobs"]["review"], "Run the model");
    assert!(model["env"].get("FALLBACK_MODEL").is_none());
}

#[test]
fn opencode_is_the_pinned_release_checked_against_its_digest() {
    let workflow = workflow(&render(ON));
    let install = step(&workflow["jobs"]["review"], "Install opencode");
    let tools = std::fs::read_to_string(root().join("pkl/Tools.pkl")).unwrap();
    for key in ["OPENCODE_VERSION", "OPENCODE_SHA256"] {
        let value = install["env"][key].as_str().unwrap();
        assert!(
            tools.contains(&format!("\"{value}\"")),
            "{key} {value} is not a pin in Tools.pkl"
        );
    }
    assert!(install["run"].as_str().unwrap().contains("sha256sum -c -"));
}

#[test]
fn the_names_agree_with_the_runner_and_the_scripts() {
    let builtin =
        std::fs::read_to_string(root().join("pkl/Builtins/issue-review/Builtin.pkl")).unwrap();
    let apply = std::fs::read_to_string(
        root().join("pkl/Builtins/issue-review/assets/issue-review-apply.sh"),
    )
    .unwrap();
    let prompt = std::fs::read_to_string(
        root().join("pkl/Builtins/issue-review/assets/issue-review-prompt.sh"),
    )
    .unwrap();
    let marker = "<!-- pantheon-scaffold:issue-review -->";
    assert!(builtin.contains(marker) && apply.contains(marker));
    for value in scaffold_core::backlog::READINESS {
        assert!(
            apply.contains(value),
            "the apply script never writes {value}"
        );
    }
    assert!(apply.contains(scaffold_core::backlog::HUMAN_LABEL));
    assert!(
        prompt.contains(scaffold_core::backlog::MARKER),
        "the prompt script must skip the backlog page"
    );
    let workflow = workflow(&render(ON));
    assert!(
        workflow["jobs"]["review"]["if"]
            .as_str()
            .unwrap()
            .contains(scaffold_core::backlog::MARKER)
    );
}

#[test]
fn backlog_readiness_gates_the_publish_and_needs_the_backlog_issue() {
    let contract = render("backlogIssue = true; backlogReadiness = \"Readiness\"");
    let backlog = content(&contract, BACKLOG);
    assert!(
        backlog
            .contains("run: mise x -- pantheon-scaffold backlog publish --readiness 'Readiness'\n"),
        "{backlog}"
    );
    assert!(
        content(
            &render("backlogIssue = true; backlogReadiness = \"Ready state\""),
            BACKLOG
        )
        .contains("--readiness 'Ready state'"),
        "a space is kept inside the quotes"
    );
    assert!(
        !error_of("backlogIssue = true; backlogReadiness = \"It's\"").is_empty(),
        "a quote is refused"
    );
    assert!(
        content(&render("backlogIssue = true"), BACKLOG)
            .contains("run: mise x -- pantheon-scaffold backlog publish\n"),
        "no flag without the option"
    );
    let error = error_of("backlogReadiness = \"Readiness\"");
    assert!(
        error.contains("options.backlogReadiness is set but options.backlogIssue is false"),
        "{error}"
    );
}

#[test]
fn the_option_with_its_builtin_left_out_is_an_error_and_a_bad_model_or_id_is_refused() {
    let error = error_of(&format!("{ON}; without {{ \"issue-review\" }}"));
    assert!(
        error
            .contains("options.issueReview is set but options.without leaves out \"issue-review\""),
        "{error}"
    );
    assert!(
        !error_of(r#"issueReview = new IssueReview { model = "no-slash"; fieldId = 1 }"#)
            .is_empty()
    );
    assert!(
        !error_of(r#"issueReview = new IssueReview { model = "a/b"; fieldId = 0 }"#).is_empty()
    );
}

#[test]
fn the_workflow_passes_actionlint() {
    let contract = render(ON);
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}

const REVIEW: &str =
    r#"issueReview = new IssueReview { model = "opencode-go/deepseek-v4.1-flash" }"#;

fn deprecations(contract: &Value) -> Vec<String> {
    contract["deprecations"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|d| {
                    format!(
                        "{}: {}",
                        d["option"].as_str().unwrap(),
                        d["instead"].as_str().unwrap()
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn backlog_gate_status_publishes_under_the_status_gate_and_needs_the_backlog_issue() {
    let contract = render("backlogIssue = true; backlogGate = \"status\"");
    let backlog = content(&contract, BACKLOG);
    assert!(
        backlog.contains("run: mise x -- pantheon-scaffold backlog publish --gate status\n"),
        "{backlog}"
    );
    assert!(deprecations(&contract).is_empty(), "{contract}");
    let error = error_of("backlogGate = \"status\"");
    assert!(
        error.contains("options.backlogGate is set but options.backlogIssue is false"),
        "{error}"
    );
    let error =
        error_of("backlogIssue = true; backlogGate = \"status\"; backlogReadiness = \"Readiness\"");
    assert!(
        error.contains("options.backlogGate and options.backlogReadiness cannot both be set"),
        "{error}"
    );
    assert!(
        !error_of("backlogIssue = true; backlogGate = \"Status\"").is_empty(),
        "only status is a gate"
    );
}

#[test]
fn the_readiness_field_options_are_listed_as_deprecated_in_the_contract() {
    let contract = render(&format!(
        "backlogIssue = true; backlogReadiness = \"Readiness\"; {ON}"
    ));
    assert_eq!(
        deprecations(&contract),
        [
            "backlogReadiness: set backlogGate = \"status\" instead, and move the Ready issues to the planned Status with `pantheon-scaffold backlog migrate-status --from Readiness --apply`",
            "issueReview.fieldId: remove it once backlogGate = \"status\" gates the page; the review moves a passing issue to the planned Status without it",
        ]
    );
}

#[test]
fn the_review_without_a_field_id_writes_only_the_status() {
    let contract = render(&format!(
        "backlogIssue = true; backlogGate = \"status\"; {REVIEW}"
    ));
    let workflow = workflow(&contract);
    let env = &step(&workflow["jobs"]["apply"], "Comment, set the Status")["env"];
    assert!(env.get("FIELD_ID").is_none(), "{env}");
    assert_eq!(env["ENCODED"], "${{ needs.review.outputs.verdict }}");
    assert!(deprecations(&contract).is_empty(), "{contract}");
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}
