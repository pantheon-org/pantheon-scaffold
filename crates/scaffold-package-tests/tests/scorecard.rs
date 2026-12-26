//! The `scorecard` builtin: OpenSSF Scorecard on a push to main and weekly, its SARIF uploaded to code scanning. Rendered for every
//! ecosystem. With `options.scorecardPublish` (the default) the results are published to the Scorecard API, which signs them with the
//! job's OIDC token and rejects a workflow that breaks its restrictions; those restrictions are asserted here, so a later edit that
//! would make the API refuse the results fails a test instead of a weekly run.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("scan-scorecard.yml");

/// The actions the Scorecard API accepts in the job that runs `ossf/scorecard-action` when the results are published.
const APPROVED: [&str; 5] = [
    "actions/checkout",
    "actions/upload-artifact",
    "github/codeql-action/upload-sarif",
    "ossf/scorecard-action",
    "step-security/harden-runner",
];

fn render(ecosystem: &str, options: &str) -> Value {
    let toolchain = if ecosystem == "rust" {
        "toolchain = \"1.96.1\";"
    } else {
        ""
    };
    let config = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"{ecosystem}\"; {toolchain} skills = false; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let path = dir.path().join("scorecard.pkl");
    std::fs::write(&path, config).unwrap();
    eval(&path).unwrap_or_else(|e| panic!("{ecosystem} {options}: {e}"))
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

fn job(contract: &Value) -> Value {
    workflow(contract)["jobs"]["analysis"].clone()
}

fn step_with(job: &Value, action: &str) -> Value {
    job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with(&format!("{action}@")))
        })
        .unwrap_or_else(|| panic!("a step uses {action}"))
        .clone()
}

#[test]
fn every_ecosystem_renders_the_workflow_by_default() {
    for ecosystem in ["rust", "typescript"] {
        assert!(
            has_file(&render(ecosystem, ""), WORKFLOW),
            "{ecosystem} renders {WORKFLOW}"
        );
    }
}

#[test]
fn without_scorecard_renders_no_workflow() {
    let contract = render("typescript", "without { \"scorecard\" }");
    assert!(!has_file(&contract, WORKFLOW));
}

#[test]
fn it_runs_on_a_push_to_main_and_weekly_never_on_a_pull_request() {
    let on = &workflow(&render("typescript", ""))["on"];
    assert_eq!(on["push"], json!({ "branches": ["main"] }));
    assert!(on["schedule"][0]["cron"].is_string(), "{on}");
    assert!(on.get("pull_request").is_none(), "{on}");
    assert!(on.get("pull_request_target").is_none(), "{on}");
}

#[test]
fn the_workflow_grants_nothing_and_the_job_holds_the_writes() {
    let contract = render("typescript", "");
    let doc = workflow(&contract);
    assert_eq!(doc["permissions"], json!({}));
    assert!(doc.get("env").is_none() && doc.get("defaults").is_none());
    assert_eq!(
        job(&contract)["permissions"],
        json!({ "security-events": "write", "id-token": "write" })
    );
}

#[test]
fn a_published_run_keeps_to_the_scorecard_api_restrictions() {
    let job = job(&render("typescript", ""));
    assert!(job["runs-on"].as_str().unwrap().starts_with("ubuntu-"));
    for key in ["env", "defaults", "container", "services"] {
        assert!(job.get(key).is_none(), "the job has no {key}");
    }
    for step in job["steps"].as_array().unwrap() {
        let uses = step["uses"].as_str().expect("every step is an action");
        let action = uses.split('@').next().unwrap();
        assert!(APPROVED.contains(&action), "{action} is not approved");
    }
    assert_eq!(
        step_with(&job, "actions/checkout")["with"]["persist-credentials"],
        json!(false)
    );
}

#[test]
fn the_results_are_published_and_uploaded_as_sarif() {
    let job = job(&render("typescript", ""));
    let scan = &step_with(&job, "ossf/scorecard-action")["with"];
    assert_eq!(scan["results_format"], json!("sarif"));
    assert_eq!(scan["results_file"], json!("results.sarif"));
    assert_eq!(scan["publish_results"], json!(true));
    let upload = step_with(&job, "github/codeql-action/upload-sarif");
    assert_eq!(upload["with"]["sarif_file"], json!("results.sarif"));
    assert_eq!(upload["if"], json!("always()"));
}

#[test]
fn a_private_repository_turns_publishing_off_and_reads_with_its_token() {
    let job = job(&render("typescript", "scorecardPublish = false"));
    assert_eq!(
        step_with(&job, "ossf/scorecard-action")["with"]["publish_results"],
        json!(false)
    );
    assert_eq!(
        job["permissions"],
        json!({ "security-events": "write", "contents": "read", "actions": "read" })
    );
}

#[test]
fn both_actions_are_pins_of_the_contract() {
    let contract = render("typescript", "");
    let pins: Vec<&str> = contract["pins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["action"].as_str().unwrap())
        .collect();
    for action in ["ossf/scorecard-action", "github/codeql-action/upload-sarif"] {
        assert!(pins.contains(&action), "{action} in {pins:?}");
    }
}

#[test]
fn both_variants_pass_actionlint() {
    for options in ["", "scorecardPublish = false"] {
        let contract = render("typescript", options);
        let out = actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]);
        assert!(out.is_empty(), "{options}: {out}");
    }
}
