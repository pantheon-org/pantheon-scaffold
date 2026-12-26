//! The Plumber score gate: `options.plumberMinPoints`. Unset (the default), only a Critical finding blocks a pull request, because the Plumber
//! action runs with `soft-fail` and `continue-on-error`. Set, the action's own score gate is switched back on, so a score under the minimum
//! blocks too, and the Critical gate stays as the second check. pkl/Builtins/plumber/tests/plumber-gate.feature shows it through the runner.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

fn config(options: &str, layout: &str) -> String {
    format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} {layout} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    )
}

fn try_render(options: &str, layout: &str) -> Result<Value, String> {
    let dir = temp_dir();
    let path = dir.path().join("plumber-gate.pkl");
    std::fs::write(&path, config(options, layout)).unwrap();
    eval(&path)
}

const SEPARATE: &str = "workflowLayout { [\"analysis\"] = \"separate\" }";

fn render(options: &str) -> Value {
    try_render(options, SEPARATE).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn error_of(options: &str) -> String {
    try_render(options, "").expect_err("the options are not valid")
}

fn plumber(contract: &Value) -> Value {
    parse_yaml(content(contract, workflow_path!("scan-plumber.yml"))).expect("the workflow parses")
}

fn steps(workflow: &Value, job: &str) -> Vec<Value> {
    workflow["jobs"][job]["steps"].as_array().unwrap().clone()
}

/// The step that runs the Plumber action.
fn action(steps: &[Value]) -> &Value {
    steps
        .iter()
        .find(|s| s["id"] == "plumber")
        .expect("the Plumber action step")
}

#[test]
fn by_default_only_a_critical_finding_blocks() {
    let workflow = plumber(&render(""));
    let steps = steps(&workflow, "plumber");
    let action = action(&steps);
    assert_eq!(action["continue-on-error"], json!(true));
    assert_eq!(action["with"]["soft-fail"], json!("true"));
    assert!(action["with"].get("min-points").is_none());
    assert!(
        steps
            .iter()
            .any(|s| s["name"] == "Gate on Critical findings")
    );
    let header = content(&render(""), workflow_path!("scan-plumber.yml"))
        .lines()
        .take(20)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        header.contains("Critical findings BLOCK the PR"),
        "{header}"
    );
}

#[test]
fn a_minimum_score_turns_the_actions_own_gate_back_on() {
    let workflow = plumber(&render("plumberMinPoints = 90"));
    let steps = steps(&workflow, "plumber");
    let action = action(&steps);
    assert_eq!(action["with"]["min-points"], json!("90"));
    assert_eq!(action["with"]["soft-fail"], json!("false"));
    // The step must be able to fail the job: `continue-on-error` would hide the gate it just switched on.
    assert!(action.get("continue-on-error").is_none(), "{action}");
    // The rest of the step is as before: no score publication, and the report the Critical gate reads.
    assert_eq!(action["with"]["score-push"], json!("false"));
    assert_eq!(action["with"]["output"], json!("results.json"));
}

#[test]
fn the_critical_gate_stays_as_the_second_check() {
    let workflow = plumber(&render("plumberMinPoints = 90"));
    let steps = steps(&workflow, "plumber");
    assert!(
        steps
            .iter()
            .any(|s| s["name"] == "Gate on Critical findings"),
        "a Critical finding must still block when the minimum score is below 100"
    );
}

#[test]
fn the_header_says_which_score_blocks() {
    let text = content(
        &render("plumberMinPoints = 90"),
        workflow_path!("scan-plumber.yml"),
    )
    .to_string();
    let header: String = text.lines().take(24).collect::<Vec<_>>().join("\n");
    assert!(header.contains("90"), "{header}");
    assert!(!header.contains("never blocks"), "{header}");
}

#[test]
fn the_job_keeps_its_id_name_and_permissions() {
    let default = plumber(&render(""));
    let gated = plumber(&render("plumberMinPoints = 100"));
    for key in ["name", "runs-on", "timeout-minutes", "permissions"] {
        assert_eq!(
            default["jobs"]["plumber"][key], gated["jobs"]["plumber"][key],
            "{key}: the required status check keeps its name"
        );
    }
    assert_eq!(default["on"], gated["on"]);
}

#[test]
fn zero_and_one_hundred_are_the_ends_of_the_range() {
    for points in [0, 100] {
        let workflow = plumber(&render(&format!("plumberMinPoints = {points}")));
        assert_eq!(
            action(&steps(&workflow, "plumber"))["with"]["min-points"],
            json!(points.to_string())
        );
    }
}

#[test]
fn the_merged_analysis_layout_carries_the_gate_too() {
    let contract = try_render(
        "plumberMinPoints = 90",
        "workflowLayout { [\"analysis\"] = \"merged\" }",
    )
    .expect("the merged layout renders");
    let analysis = parse_yaml(content(&contract, workflow_path!("scan-analysis.yml")))
        .expect("analysis parses");
    let steps = steps(&analysis, "plumber");
    let action = action(&steps);
    assert_eq!(action["with"]["min-points"], json!("90"));
    assert!(action.get("continue-on-error").is_none());
}

#[test]
fn a_score_outside_zero_to_one_hundred_is_refused() {
    for points in ["101", "-1"] {
        let error = error_of(&format!("plumberMinPoints = {points}"));
        assert!(error.contains("options.plumberMinPoints"), "{error}");
        assert!(error.contains("0 to 100"), "{error}");
    }
}

#[test]
fn a_minimum_score_with_plumber_left_out_is_refused() {
    let error = error_of("plumberMinPoints = 90; without { \"plumber\" }");
    assert!(error.contains("options.plumberMinPoints"), "{error}");
    assert!(error.contains("\"plumber\""), "{error}");
}

#[test]
fn the_rendered_workflow_passes_actionlint_with_and_without_the_gate() {
    for options in ["", "plumberMinPoints = 90"] {
        let contract = render(options);
        let text = content(&contract, workflow_path!("scan-plumber.yml"));
        let report = actionlint(&[(workflow_path!("scan-plumber.yml"), text)]);
        assert_eq!(report, "", "{options}");
    }
}
