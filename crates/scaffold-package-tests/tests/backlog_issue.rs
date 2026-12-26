//! The `backlog-issue` builtin: the workflow that keeps the backlog order in one pinned issue with `pantheon-scaffold backlog publish`, and
//! the `needs-human` label it adds to `.github/labels.txt`. Off by default (`options.backlogIssue`), because it writes to the tracker, so a
//! consumer that does not opt in gets nothing.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("repo-backlog-issue.yml");
const LABELS: &str = ".github/labels.txt";

fn config(options: &str, files: bool) -> String {
    let files = if files {
        "files { ...Builtins.standardFiles(options) }\n"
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
    let path = dir.path().join("backlog-issue.pkl");
    std::fs::write(&path, config(options, true)).unwrap();
    eval(&path).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn error_of(options: &str) -> String {
    let dir = temp_dir();
    let path = dir.path().join("backlog-issue.pkl");
    std::fs::write(&path, config(options, false)).unwrap();
    eval(&path).expect_err("the options are not valid")
}

fn on() -> Value {
    render("backlogIssue = true")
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

#[test]
fn the_default_renders_no_workflow_and_no_label() {
    let contract = render("");
    assert!(
        !has_file(&contract, WORKFLOW),
        "{WORKFLOW} is rendered by default"
    );
    let labels = content(&contract, LABELS);
    assert!(!labels.contains("needs-human"), "{labels}");
}

#[test]
fn the_option_publishes_on_issue_events_nightly_and_by_hand() {
    let workflow = workflow(&on());
    assert_eq!(workflow["name"], "Repo: Backlog issue");
    let types: Vec<&str> = workflow["on"]["issues"]["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect();
    for wanted in [
        "opened",
        "edited",
        "closed",
        "reopened",
        "labeled",
        "unlabeled",
    ] {
        assert!(
            types.contains(&wanted),
            "{wanted} is not a trigger: {types:?}"
        );
    }
    assert!(workflow["on"]["schedule"][0]["cron"].is_string());
    assert!(workflow["on"]["workflow_dispatch"].is_object());
    assert!(
        workflow["on"].get("pull_request").is_none()
            && workflow["on"].get("pull_request_target").is_none(),
        "a fork's token is read-only, so pull requests are picked up by the nightly run"
    );
    assert_eq!(workflow["permissions"], json!({}));
    assert_eq!(workflow["concurrency"]["cancel-in-progress"], true);
}

#[test]
fn the_job_writes_issues_only_and_skips_its_own_edit() {
    let job = &workflow(&on())["jobs"]["publish"];
    assert_eq!(
        job["permissions"],
        json!({ "contents": "read", "issues": "write", "pull-requests": "read" }),
        "no contents: write, so the page can never be a commit (ADR-0029)"
    );
    assert!(
        job["if"]
            .as_str()
            .unwrap()
            .contains("startsWith(github.event.issue.body, '<!-- pantheon-scaffold:backlog -->')"),
        "{}",
        job["if"]
    );
    let steps = job["steps"].as_array().unwrap();
    let publish = steps.last().unwrap();
    assert_eq!(
        publish["run"],
        "mise x -- pantheon-scaffold backlog publish"
    );
    assert_eq!(publish["env"]["GH_TOKEN"], "${{ github.token }}");
    assert_eq!(publish["env"]["GH_REPO"], "${{ github.repository }}");
}

#[test]
fn the_marker_and_the_label_are_the_runners() {
    let job = &workflow(&on())["jobs"]["publish"];
    assert!(
        job["if"]
            .as_str()
            .unwrap()
            .contains(scaffold_core::backlog::MARKER),
        "the workflow and the runner must agree on the marker"
    );
    let contract = on();
    let labels = content(&contract, LABELS);
    assert!(
        labels
            .lines()
            .any(|line| line.starts_with(&format!("{}|", scaffold_core::backlog::HUMAN_LABEL))),
        "sync-labels creates the label the page reads: {labels}"
    );
}

#[test]
fn the_label_needs_sync_labels() {
    let contract = render("backlogIssue = true; without { \"sync-labels\" }");
    assert!(has_file(&contract, WORKFLOW));
    assert!(!has_file(&contract, LABELS));
}

#[test]
fn the_workflow_passes_actionlint() {
    let contract = on();
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}

#[test]
fn the_option_with_the_builtin_left_out_fails_and_names_both() {
    let error = error_of("backlogIssue = true; without { \"backlog-issue\" }");
    assert!(
        error.contains(
            "options.backlogIssue is true but options.without leaves out \"backlog-issue\""
        ),
        "{error}"
    );
}

#[test]
fn with_the_issue_review_the_page_also_refreshes_when_a_review_completes() {
    assert!(
        workflow(&on())["on"].get("workflow_run").is_none(),
        "no review, nothing to follow"
    );
    let contract = render(
        r#"backlogIssue = true; backlogGate = "status"; issueReview = new IssueReview { model = "opencode-go/deepseek-v4.1-flash" }"#,
    );
    let workflow = workflow(&contract);
    let review = parse_yaml(content(&contract, workflow_path!("repo-issue-review.yml")))
        .expect("the review workflow parses");
    assert_eq!(
        workflow["on"]["workflow_run"],
        json!({ "workflows": [review["name"]], "types": ["completed"] }),
        "the trigger names the review workflow as it is rendered"
    );
    assert!(
        content(&contract, WORKFLOW)
            .contains("'on': # zizmor: ignore[dangerous-triggers] follows the issue review"),
        "the trigger carries the reason zizmor accepts it for"
    );
    assert!(
        !content(&on(), WORKFLOW).contains("zizmor: ignore"),
        "no review, no trigger to accept"
    );
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}
