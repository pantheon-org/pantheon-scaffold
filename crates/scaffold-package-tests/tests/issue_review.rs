//! The `issue-review` builtin (#684, ADR-0060): the workflow that reviews a new issue and sets its Readiness field, its two scripts and the
//! review checklist. Off by default (`options.issueReview`), because it sends issue text to a model provider and writes to the tracker. The model
//! job holds no GitHub token in its model step and no write permission; the apply job holds `issues: write` and no provider key.

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = ".github/workflows/issue-review.yml";
const BACKLOG: &str = ".github/workflows/backlog-issue.yml";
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
    let env = &step(apply, "Comment, set Readiness")["env"];
    assert_eq!(env["FIELD_ID"], "51745934");
    assert_eq!(env["ENCODED"], "${{ needs.review.outputs.verdict }}");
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
