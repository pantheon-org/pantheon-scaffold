//! The `telemetry` builtin: the opt-in report of a consumer's onboarding to pantheon-scaffold (ADR-0044). Off by default
//! (`options.telemetry`), so a consumer that does not opt in gets nothing. The token the job asks for is pinned to Issues write on one
//! repository, so a change that widens it fails here.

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
fn the_token_asks_for_issues_write_on_one_repository_and_nothing_else() {
    let contract = render("telemetry = true").unwrap();
    let workflow = parse_yaml(content(&contract, WORKFLOW)).unwrap();
    let steps = workflow["jobs"]["report"]["steps"].as_array().unwrap();
    let mint = steps
        .iter()
        .find(|s| s["id"] == "reporter-token")
        .expect("the job mints a token");
    let inputs = mint["with"].as_object().unwrap();
    let permissions: Vec<&str> = inputs
        .keys()
        .filter(|k| k.starts_with("permission-"))
        .map(String::as_str)
        .collect();
    assert_eq!(permissions, ["permission-issues"]);
    assert_eq!(inputs["permission-issues"], "write");
    assert_eq!(inputs["owner"], "pantheon-org");
    assert_eq!(inputs["repositories"], "pantheon-scaffold");
    assert_eq!(workflow["permissions"]["contents"], "read");
}

#[test]
fn nothing_is_sent_unless_the_app_is_configured() {
    let contract = render("telemetry = true").unwrap();
    let workflow = parse_yaml(content(&contract, WORKFLOW)).unwrap();
    let steps = workflow["jobs"]["report"]["steps"].as_array().unwrap();
    for name in [
        "Mint a token that can only comment on pantheon-scaffold issues",
        "Send the report",
    ] {
        let step = steps.iter().find(|s| s["name"] == name).expect(name);
        assert_eq!(step["if"], "env.REPORTER_CONFIGURED == 'true'", "{name}");
    }
}

#[test]
fn on_with_the_builtin_left_out_fails_and_names_both_options() {
    let message = render("telemetry = true; without { \"telemetry\" }").unwrap_err();
    assert!(
        message.contains("options.telemetry is true but options.without leaves out \"telemetry\""),
        "{message}"
    );
}
