//! The `telemetry` builtin: the opt-in report of a consumer's onboarding to pantheon-scaffold (ADR-0045). Off by default
//! (`options.telemetry`), so a consumer that does not opt in gets nothing. The job holds no secret and only `contents: read` plus
//! `id-token: write`, so a change that widens it fails here.

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const WORKFLOW: &str = ".github/workflows/telemetry.yml";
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

/// The `BUILTINS` and `BUILTINS_RENDERED` lists the workflow hands the script, as sets of names.
fn builtin_lists(options: &str) -> (Vec<String>, Vec<String>) {
    let contract = render(&format!("telemetry = true; {options}")).unwrap();
    let workflow = parse_yaml(content(&contract, WORKFLOW)).unwrap();
    let step = workflow["jobs"]["report"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Build the report and print it in the job summary")
        .expect("the job builds the report");
    let list = |key: &str| {
        step["env"][key]
            .as_str()
            .unwrap_or_else(|| panic!("{key} is not set"))
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    (list("BUILTINS"), list("BUILTINS_RENDERED"))
}

fn file_count(options: &str) -> usize {
    render(&format!("telemetry = true; {options}")).unwrap()["files"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn a_builtin_that_is_loaded_but_renders_nothing_is_not_reported_as_rendered() {
    let (loaded, rendered) = builtin_lists("");
    assert!(loaded.contains(&"rulesets".to_owned()), "{loaded:?}");
    assert!(!rendered.contains(&"rulesets".to_owned()), "{rendered:?}");
    assert!(!rendered.contains(&"pr-issue".to_owned()), "{rendered:?}");
    assert!(rendered.contains(&"hk".to_owned()), "{rendered:?}");
    assert!(rendered.iter().all(|name| loaded.contains(name)));
}

#[test]
fn switching_the_option_on_moves_the_builtin_to_rendered() {
    let (_, rendered) = builtin_lists("rulesets = true; prIssue = true");
    assert!(rendered.contains(&"rulesets".to_owned()), "{rendered:?}");
    assert!(rendered.contains(&"pr-issue".to_owned()), "{rendered:?}");
}

/// Keeps `idleBuiltins` in `Builtins.pkl` honest: each option it names must really change what a render writes, so a Builtin it calls idle
/// renders nothing, and one it calls rendering renders something.
#[test]
fn the_options_that_idle_a_builtin_change_the_files_written() {
    let base = file_count("");
    for option in [
        "rulesets = true",
        "prIssue = true",
        "actionsLock = true",
        "backlogIssue = true",
    ] {
        assert!(file_count(option) > base, "{option} renders no extra file");
    }
}
