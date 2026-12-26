//! The `pr-issue` builtin: the required check that makes a pull request name an issue and fill in its template, the three scripts it
//! renders, and the `hk` pre-push step that puts the issue in the branch name. Off by default (`options.prIssue`), so a consumer that does
//! not opt in gets nothing; `options.prTemplate` decides whether the template step fails, warns or is left out.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, asset_path, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("pr-issue.yml");
const CHECK: &str = ".github/scripts/check-pr-issue.sh";
const TEMPLATE: &str = ".github/scripts/check-pr-template.sh";
const BRANCH: &str = ".github/scripts/check-branch-issue.sh";
const HK_SHARED: &str = ".github/hk.shared.pkl";

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("pr-issue.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn on() -> Value {
    render("prIssue = true")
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
    let config = dir.path().join("pr-issue.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).expect_err("the options are not valid")
}

#[test]
fn the_default_renders_nothing_at_all() {
    let contract = render("");
    for path in [WORKFLOW, CHECK, TEMPLATE, BRANCH] {
        assert!(!has_file(&contract, path), "{path} is rendered by default");
    }
    assert!(
        !content(&contract, HK_SHARED).contains("issue-branch"),
        "the hk pre-push step is rendered by default"
    );
}

#[test]
fn the_option_renders_the_workflow_and_the_scripts_executable_and_verbatim() {
    let contract = on();
    for path in [WORKFLOW, CHECK, TEMPLATE, BRANCH] {
        assert!(has_file(&contract, path), "{path} is not rendered");
    }
    assert_eq!(
        content(&contract, CHECK),
        read(&asset_path("check-pr-issue.sh"))
    );
    assert_eq!(
        content(&contract, TEMPLATE),
        read(&asset_path("check-pr-template.sh"))
    );
    assert_eq!(mode(&contract, TEMPLATE), "0755");
    assert_eq!(
        content(&contract, BRANCH),
        read(&asset_path("check-branch-issue.sh"))
    );
    assert_eq!(mode(&contract, CHECK), "0755");
    assert_eq!(mode(&contract, BRANCH), "0755");
}

#[test]
fn the_job_is_the_required_check_and_always_reports() {
    let workflow = workflow(&on());
    assert_eq!(workflow["name"], "PR: Issue link");
    let job = &workflow["jobs"]["pr-issue"];
    assert_eq!(job["name"], "Pull Request Issue", "the check context");
    assert_eq!(job["runs-on"], "ubuntu-latest");
    assert_eq!(job["timeout-minutes"], 5);
    assert_eq!(
        workflow["permissions"],
        json!({ "contents": "read", "issues": "read", "pull-requests": "read" }),
        "the labels need pull-requests: read, and the Refs check reads issue types"
    );
    let mut triggers: Vec<&str> = workflow["on"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    triggers.sort_unstable();
    assert_eq!(triggers, ["pull_request"]);
    let types: Vec<&str> = workflow["on"]["pull_request"]["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect();
    assert_eq!(
        types,
        [
            "opened",
            "edited",
            "reopened",
            "synchronize",
            "labeled",
            "unlabeled"
        ],
        "adding or removing the no-issue-needed label re-runs the check"
    );
    assert!(
        workflow["on"]["pull_request"].get("branches").is_none(),
        "a required check must report on every pull request, so it cannot be path- or branch-filtered"
    );
    assert!(workflow["on"]["pull_request"].get("paths").is_none());
}

/// A bot opens a pull request and labels it in the same second, so `opened` and `labeled` start two runs. Cancelling the
/// first leaves a cancelled check run on the commit, and Renovate counts the branch as green only when every check run is
/// a success, neutral or skipped, so it never automerges (#716). A bot's pull request is exempt from the check, so both
/// runs pass; a person's pull request still cancels the older run, whose description may be stale.
#[test]
fn runs_on_a_bot_pull_request_are_never_cancelled() {
    let workflow = workflow(&on());
    assert_eq!(
        workflow["concurrency"],
        json!({
            "group": "${{ github.workflow }}-${{ github.event.pull_request.number }}",
            "cancel-in-progress": "${{ github.event.pull_request.user.type != 'Bot' }}"
        })
    );
}

fn steps(contract: &Value) -> Vec<Value> {
    workflow(contract)["jobs"]["pr-issue"]["steps"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn the_label_is_read_once_from_the_api_and_handed_to_both_checks() {
    let steps = steps(&on());
    assert_eq!(steps.len(), 4);
    assert!(
        steps[0]["uses"]
            .as_str()
            .unwrap()
            .starts_with("actions/checkout@")
    );
    assert_eq!(steps[1]["id"], "labels");
    let run = steps[1]["run"].as_str().unwrap();
    assert!(
        run.contains("gh api \"repos/$REPO/issues/$PR_NUMBER/labels\""),
        "{run}"
    );
    assert!(run.contains("no-issue-needed"), "{run}");
    assert!(run.contains("$GITHUB_OUTPUT"), "{run}");
    assert_eq!(
        steps[1]["env"],
        json!({
            "GH_TOKEN": "${{ github.token }}",
            "REPO": "${{ github.repository }}",
            "PR_NUMBER": "${{ github.event.pull_request.number }}",
        })
    );
    for step in &steps[1..] {
        let run = step["run"].as_str().unwrap();
        assert!(
            !run.contains("${{"),
            "a value from the pull request is never pasted into the run block: {run}"
        );
    }
}

#[test]
fn the_issue_step_passes_the_description_through_env() {
    let steps = steps(&on());
    assert_eq!(steps[2]["name"], "Check the description names an issue");
    assert_eq!(
        steps[2]["run"].as_str().unwrap().trim(),
        "bash .github/scripts/check-pr-issue.sh"
    );
    assert_eq!(
        steps[2]["env"],
        json!({
            "PR_NUMBER": "${{ github.event.pull_request.number }}",
            "PR_BODY": "${{ github.event.pull_request.body }}",
            "PR_AUTHOR_TYPE": "${{ github.event.pull_request.user.type }}",
            "NO_ISSUE_NEEDED_LABEL": "${{ steps.labels.outputs.no-issue-needed }}",
            "PR_ISSUE_REFS_MODE": "enforce",
            "GH_TOKEN": "${{ github.token }}",
            "REPO": "${{ github.repository }}",
        })
    );
}

#[test]
fn the_template_step_runs_even_when_the_issue_step_failed_and_enforces_by_default() {
    let steps = steps(&on());
    assert_eq!(
        steps[3]["name"],
        "Check the description fills in the template"
    );
    assert_eq!(
        steps[3]["if"], "!cancelled()",
        "both findings are reported in one run, so the author fixes the description once"
    );
    assert_eq!(
        steps[3]["run"].as_str().unwrap().trim(),
        "bash .github/scripts/check-pr-template.sh"
    );
    assert_eq!(
        steps[3]["env"],
        json!({
            "PR_BODY": "${{ github.event.pull_request.body }}",
            "PR_AUTHOR_TYPE": "${{ github.event.pull_request.user.type }}",
            "NO_ISSUE_NEEDED_LABEL": "${{ steps.labels.outputs.no-issue-needed }}",
            "PR_TEMPLATE_MODE": "enforce",
        })
    );
}

#[test]
fn pr_template_warn_reports_without_failing() {
    let steps = steps(&render("prIssue = true; prTemplate = \"warn\""));
    assert_eq!(steps[3]["env"]["PR_TEMPLATE_MODE"], "warn");
}

#[test]
fn pr_template_off_leaves_the_step_and_its_script_out() {
    let contract = render("prIssue = true; prTemplate = \"off\"");
    let steps = steps(&contract);
    assert_eq!(steps.len(), 3);
    assert!(
        steps
            .iter()
            .all(|s| s["name"] != "Check the description fills in the template")
    );
    assert!(!has_file(&contract, TEMPLATE));
    assert!(has_file(&contract, CHECK));
}

#[test]
fn pr_template_without_pr_issue_fails_and_names_both() {
    let message = error_of("prTemplate = \"warn\"");
    assert!(
        message.contains("options.prTemplate is \"warn\" but options.prIssue is false"),
        "{message}"
    );
}

#[test]
fn pr_issue_refs_warn_reports_without_failing_and_still_reads_types() {
    let contract = render("prIssue = true; prIssueRefs = \"warn\"");
    let step = &steps(&contract)[2];
    assert_eq!(step["env"]["PR_ISSUE_REFS_MODE"], "warn");
    assert_eq!(step["env"]["REPO"], "${{ github.repository }}");
    assert_eq!(workflow(&contract)["permissions"]["issues"], "read");
}

#[test]
fn pr_issue_refs_off_drops_the_lookup_and_its_permission() {
    let contract = render("prIssue = true; prIssueRefs = \"off\"");
    let step = &steps(&contract)[2];
    assert_eq!(
        step["env"],
        json!({
            "PR_NUMBER": "${{ github.event.pull_request.number }}",
            "PR_BODY": "${{ github.event.pull_request.body }}",
            "PR_AUTHOR_TYPE": "${{ github.event.pull_request.user.type }}",
            "NO_ISSUE_NEEDED_LABEL": "${{ steps.labels.outputs.no-issue-needed }}",
            "PR_ISSUE_REFS_MODE": "off",
        })
    );
    assert_eq!(
        workflow(&contract)["permissions"],
        json!({ "contents": "read", "pull-requests": "read" })
    );
}

#[test]
fn pr_issue_refs_without_pr_issue_fails_and_names_both() {
    let message = error_of("prIssueRefs = \"warn\"");
    assert!(
        message.contains("options.prIssueRefs is \"warn\" but options.prIssue is false"),
        "{message}"
    );
}

#[test]
fn every_mode_passes_actionlint() {
    for mode in ["enforce", "warn", "off"] {
        let contract = render(&format!(
            "prIssue = true; prTemplate = \"{mode}\"; prIssueRefs = \"{mode}\""
        ));
        assert_eq!(
            actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]),
            "",
            "{mode}"
        );
    }
}

#[test]
fn the_workflow_passes_actionlint() {
    let contract = on();
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}

#[test]
fn the_branch_gate_is_a_pre_push_step_only_when_the_option_is_on() {
    let off = render("");
    let on = on();
    assert!(!content(&off, HK_SHARED).contains("issue-branch"));
    let shared = content(&on, HK_SHARED);
    assert!(shared.contains(r#"["issue-branch"]"#), "{shared}");
    assert!(
        shared.contains("bash .github/scripts/check-branch-issue.sh"),
        "{shared}"
    );
    // It is a pre-push step, not a pre-commit one: a commit is not a pull request, a push is the last moment before one.
    let pre_push = shared.split("function prePush()").nth(1).unwrap_or("");
    assert!(pre_push.contains("issue-branch"), "{shared}");
    let pre_commit = shared
        .split("function preCommit()")
        .nth(1)
        .unwrap_or("")
        .split("function prePush()")
        .next()
        .unwrap_or("");
    assert!(!pre_commit.contains("issue-branch"), "{pre_commit}");
}

/// The branch gate accepts a branch type by name, and the list is a copy of `.github/commit-types.txt`. Two lists that must agree is how a
/// version string drifted before, so the copy is compared here, as the title gate's copy is compared by check-commit-types.sh.
#[test]
fn the_branch_types_are_the_commit_types() {
    let contract = on();
    let mut canonical: Vec<String> = content(&contract, ".github/commit-types.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect();
    assert!(!canonical.is_empty(), "no commit types rendered");

    let asset = read(&asset_path("check-branch-issue.sh"));
    let pattern_line = asset
        .lines()
        .find(|l| l.starts_with("pattern='^("))
        .expect("the branch pattern line");
    let mut copied: Vec<String> = pattern_line
        .trim_start_matches("pattern='^(")
        .split(')')
        .next()
        .unwrap()
        .split('|')
        .map(str::to_owned)
        .collect();

    canonical.sort_unstable();
    copied.sort_unstable();
    assert_eq!(
        copied, canonical,
        "the branch types drifted from commit-types.txt"
    );
}

#[test]
fn the_option_with_the_builtin_left_out_fails_and_names_both() {
    let message = error_of("prIssue = true; without { \"pr-issue\" }");
    assert!(
        message.contains("options.prIssue is true but options.without leaves out \"pr-issue\""),
        "{message}"
    );
}
