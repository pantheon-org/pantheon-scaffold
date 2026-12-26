//! The `actions-lock` builtin: the workflow that verifies `.github/workflows/actions.lock` with `gh actions-lock`, and the step that
//! regenerates the lock in the consumer upgrade pull request. Off by default (`options.actionsLock`), so a consumer that does not opt in
//! gets nothing.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("ci-actions-lock.yml");
const UPGRADE: &str = workflow_path!("repo-upgrade-scaffold.yml");

fn config(options: &str, files: bool) -> String {
    let files = if files {
        "files { ...Builtins.standardFiles(options) }\n"
    } else {
        ""
    };
    format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options); [\"upgrade-scaffold\"] = Builtins.upgradeWorkflow(options) }}\n{files}",
        root = root().to_string_lossy()
    )
}

fn render(options: &str) -> Value {
    let dir = temp_dir();
    let path = dir.path().join("actions-lock.pkl");
    std::fs::write(&path, config(options, true)).unwrap();
    eval(&path).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn error_of(options: &str) -> String {
    let dir = temp_dir();
    let path = dir.path().join("actions-lock.pkl");
    std::fs::write(&path, config(options, false)).unwrap();
    eval(&path).expect_err("the options are not valid")
}

fn on() -> Value {
    render("actionsLock = true")
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

fn workflow(contract: &Value, path: &str) -> Value {
    parse_yaml(content(contract, path)).expect("the workflow parses")
}

fn upgrade_steps(contract: &Value) -> Vec<Value> {
    workflow(contract, UPGRADE)["jobs"]["upgrade"]["steps"]
        .as_array()
        .unwrap()
        .clone()
}

fn step_names(steps: &[Value]) -> Vec<String> {
    steps
        .iter()
        .filter_map(|s| s["name"].as_str().map(str::to_owned))
        .collect()
}

/// The pin of the verify action, as `Pins.pkl` records it: the commit and the `verify/vX.Y.Z` tag, which the runner appends as a comment.
fn verify_pin(contract: &Value) -> (String, String) {
    let pin = contract["pins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["action"] == "github/gh-actions-lock")
        .expect("the verify action is a pin of the contract");
    (
        pin["sha"].as_str().unwrap().to_owned(),
        pin["version"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn the_default_renders_no_workflow_and_no_upgrade_step() {
    let contract = render("");
    assert!(
        !has_file(&contract, WORKFLOW),
        "{WORKFLOW} is rendered by default"
    );
    let text = content(&contract, UPGRADE);
    assert!(
        !text.contains("gh-actions-lock"),
        "the upgrade workflow regenerates the lock by default: {text}"
    );
}

#[test]
fn the_verify_action_is_pinned_to_its_verify_tag() {
    let (sha, version) = verify_pin(&on());
    assert_eq!(sha.len(), 40, "{sha}");
    assert!(
        version.starts_with("verify/v"),
        "the plain vX.Y.Z tag of the action runs the previous CLI release, so the pin is the verify/ tag: {version}"
    );
}

#[test]
fn the_option_renders_a_verify_job_on_every_pull_request_and_push_to_main() {
    let contract = on();
    let workflow = workflow(&contract, WORKFLOW);
    assert_eq!(workflow["name"], "CI: Actions lock");
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    assert_eq!(workflow["on"]["push"]["branches"], json!(["main"]));
    assert!(workflow["on"]["pull_request"].is_object());
    assert!(
        workflow["on"]["pull_request"].get("paths").is_none(),
        "a check that may be required cannot be path-filtered"
    );
    let job = &workflow["jobs"]["verify"];
    assert_eq!(job["name"], "Verify actions.lock", "the check context");
    let steps = job["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert!(
        steps[0]["uses"]
            .as_str()
            .unwrap()
            .starts_with("actions/checkout@")
    );
    assert_eq!(steps[0]["with"]["persist-credentials"], false);
    let (sha, _) = verify_pin(&contract);
    assert_eq!(
        steps[1]["uses"],
        format!("github/gh-actions-lock@{sha}"),
        "the action is pinned to the commit"
    );
    assert!(
        steps[1].get("with").is_none(),
        "the default args are --verify with the job's token: {}",
        steps[1]
    );
}

#[test]
fn the_upgrade_pull_request_regenerates_the_lock_without_narrowing_the_pins() {
    let contract = on();
    let steps = upgrade_steps(&contract);
    let names = step_names(&steps);
    let upgrade = names.iter().position(|n| n == "Upgrade").unwrap();
    let lock = names
        .iter()
        .position(|n| n == "Regenerate actions.lock")
        .expect("the regenerate step");
    let open = names
        .iter()
        .position(|n| n == "Open the pull request")
        .unwrap();
    assert!(
        upgrade < lock && lock < open,
        "the lock is regenerated after the render and before the commit: {names:?}"
    );
    let step = steps
        .iter()
        .find(|s| s["name"] == "Regenerate actions.lock")
        .unwrap();
    let (sha, _) = verify_pin(&contract);
    assert_eq!(step["uses"], format!("github/gh-actions-lock@{sha}"));
    assert_eq!(step["if"], "steps.latest.outputs.needed == 'true'");
    assert_eq!(
        step["with"],
        json!({
            "args": "--no-narrow",
            "token": "${{ steps.app-token.outputs.token }}",
        }),
        "without --no-narrow a fix run rewrites every commit pin to its tag, and check then reports the rendered workflows as drift"
    );
}

#[test]
fn both_workflows_pass_actionlint() {
    let contract = on();
    assert_eq!(
        actionlint(&[
            (WORKFLOW, content(&contract, WORKFLOW)),
            (UPGRADE, content(&contract, UPGRADE)),
        ]),
        ""
    );
}

#[test]
fn the_option_with_the_builtin_left_out_fails_and_names_both() {
    let error = error_of("actionsLock = true; without { \"actions-lock\" }");
    assert!(
        error.contains(
            "options.actionsLock is true but options.without leaves out \"actions-lock\""
        ),
        "{error}"
    );
}
