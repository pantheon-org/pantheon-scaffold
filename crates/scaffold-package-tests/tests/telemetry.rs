//! The `telemetry` builtin: the opt-in report of a consumer's onboarding to pantheon-scaffold (ADR-0045). Off by default
//! (`options.telemetry`), so a consumer that does not opt in gets nothing. The job holds no secret and only `contents: read` plus
//! `id-token: write`, so a change that widens it fails here.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const WORKFLOW: &str = workflow_path!("repo-telemetry.yml");
const SCRIPT: &str = ".github/scripts/send-adoption-report.sh";

fn render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("telemetry.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

#[test]
fn the_default_renders_nothing() {
    let contract = render("").unwrap();
    assert!(!has_file(&contract, WORKFLOW));
    assert!(!has_file(&contract, SCRIPT));
}

#[test]
fn on_renders_the_workflow_and_the_script() {
    let contract = render("telemetry = true").unwrap();
    assert!(has_file(&contract, WORKFLOW));
    assert!(has_file(&contract, SCRIPT));
    assert_eq!(actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]), "");
}

#[test]
fn the_job_holds_no_secret_and_only_read_plus_the_oidc_permission() {
    let contract = render("telemetry = true").unwrap();
    let text = content(&contract, WORKFLOW);
    let workflow = parse_yaml(text).unwrap();
    let job = &workflow["jobs"]["report"];
    let permissions = job["permissions"].as_object().unwrap();
    let mut names: Vec<&str> = permissions.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["contents", "id-token"]);
    assert_eq!(permissions["contents"], "read");
    assert_eq!(permissions["id-token"], "write");
    assert_eq!(workflow["permissions"]["contents"], "read");
    // No secret, no App token action: the verifier holds the App key, not the consumer.
    assert!(!text.contains("secrets."), "{text}");
    assert!(!text.contains("create-github-app-token"), "{text}");
}

#[test]
fn the_report_goes_to_the_verifier_with_the_fixed_audience() {
    let contract = render("telemetry = true").unwrap();
    let workflow = parse_yaml(content(&contract, WORKFLOW)).unwrap();
    let steps = workflow["jobs"]["report"]["steps"].as_array().unwrap();
    let send = steps
        .iter()
        .find(|s| s["name"] == "Send the report with this job's OIDC token")
        .expect("the job sends the report");
    assert_eq!(
        send["env"]["ADOPTION_AUDIENCE"],
        "pantheon-scaffold-adoption"
    );
    assert!(
        send["env"]["ADOPTION_ENDPOINT"]
            .as_str()
            .unwrap()
            .starts_with("https://"),
    );
}

#[test]
fn on_with_the_builtin_left_out_fails_and_names_both_options() {
    let message = render("telemetry = true; without { \"telemetry\" }").unwrap_err();
    assert!(
        message.contains("options.telemetry is true but options.without leaves out \"telemetry\""),
        "{message}"
    );
}

/// The Builtins the contract names as the owner of at least one file.
fn owners(options: &str) -> Vec<String> {
    let contract = render(&format!("telemetry = true; {options}")).unwrap();
    let mut names: Vec<String> = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| f["builtins"].as_array().cloned().unwrap_or_default())
        .map(|name| name.as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names.dedup();
    names
}

#[test]
fn a_builtin_whose_option_is_off_owns_no_file() {
    let owners = owners("");
    assert!(!owners.contains(&"rulesets".to_owned()), "{owners:?}");
    assert!(!owners.contains(&"pr-issue".to_owned()), "{owners:?}");
    assert!(owners.contains(&"no-cache-files".to_owned()), "{owners:?}");
    assert!(owners.contains(&"telemetry".to_owned()), "{owners:?}");
}

#[test]
fn switching_the_option_on_makes_the_builtin_own_files() {
    let owners = owners(
        "rulesets = true; prIssue = true; actionsLock = true; backlogIssue = true; bdd = true; conflictMarkers = true; shellScripts = true; evaluatedProjects = true; issueFieldVariables = true",
    );
    for name in [
        "rulesets",
        "pr-issue",
        "actions-lock",
        "backlog-issue",
        "bdd",
        "conflict-markers",
        "shell-scripts",
        "evaluated-projects",
        "issue-field-variables",
    ] {
        assert!(owners.contains(&name.to_owned()), "{name}: {owners:?}");
    }
}

/// Every file a Builtin renders names its Builtin, so the manifest, and with it the adoption report, can say which Builtins render a file.
/// A file with no owner is a bug in `Builtins.pkl`: tag it there with `ownedBy` or `workflowOf`.
#[test]
fn every_rendered_file_names_the_builtin_that_renders_it() {
    let contract = render("telemetry = true; rulesets = true; prIssue = true; actionsLock = true; backlogIssue = true; bdd = true; conflictMarkers = true; shellScripts = true; evaluatedProjects = true; issueFieldVariables = true").unwrap();
    let unowned: Vec<&str> = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["builtins"].as_array().is_none_or(Vec::is_empty))
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert!(unowned.is_empty(), "files with no Builtin: {unowned:?}");
}
