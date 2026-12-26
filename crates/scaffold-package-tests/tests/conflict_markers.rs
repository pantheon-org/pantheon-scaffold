//! The `conflict-markers` builtin (#675): the workflow that fails when a tracked file holds a merge-conflict marker, the script it runs,
//! and the `hk` pre-commit step that runs the same script on the staged files. Off by default, so a consumer that does not set
//! `options.conflictMarkers` renders nothing new.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, asset_path, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("ci-conflict-markers.yml");
const SCRIPT: &str = ".github/scripts/check-conflict-markers.sh";
const HK_SHARED: &str = ".github/hk.shared.pkl";
const HK_STEP: &str = "bash .github/scripts/check-conflict-markers.sh -- {{files}}";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("conflict-markers.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn render(options: &str) -> Value {
    try_render(options).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

#[test]
fn a_consumer_that_does_not_opt_in_gets_no_workflow_script_or_hook_step() {
    let contract = render("");
    assert!(
        !has_file(&contract, WORKFLOW),
        "the workflow is rendered without the option"
    );
    assert!(
        !has_file(&contract, SCRIPT),
        "the script is rendered without the option"
    );
    assert!(
        !content(&contract, HK_SHARED).contains("conflict-markers"),
        "the hk step is rendered without the option"
    );
}

#[test]
fn opting_in_renders_the_workflow_the_script_and_the_hook_step() {
    let contract = render("conflictMarkers = true");
    assert!(
        has_file(&contract, WORKFLOW),
        "the workflow is not rendered"
    );
    assert!(has_file(&contract, SCRIPT), "the script is not rendered");
    assert_eq!(mode(&contract, SCRIPT), "0755");
    assert!(
        content(&contract, HK_SHARED).contains("[\"conflict-markers\"]"),
        "the hk pre-commit step is not rendered"
    );
    assert!(
        content(&contract, HK_SHARED).contains(HK_STEP),
        "the hk step runs the script on the staged files, after --"
    );
}

#[test]
fn the_script_is_rendered_verbatim_from_its_asset() {
    let contract = render("conflictMarkers = true");
    assert_eq!(
        content(&contract, SCRIPT),
        read(&asset_path("check-conflict-markers.sh"))
    );
}

#[test]
fn the_option_with_its_builtin_left_out_is_an_error() {
    let err = try_render("conflictMarkers = true; without { \"conflict-markers\" }").unwrap_err();
    assert!(
        err.contains(
            "options.conflictMarkers is true but options.without leaves out \"conflict-markers\""
        ),
        "{err}"
    );
}

#[test]
fn leaving_hk_out_keeps_the_workflow() {
    let contract = render("conflictMarkers = true; without { \"hk\" }");
    assert!(
        has_file(&contract, WORKFLOW),
        "CI is the gate a hook bypass cannot skip"
    );
    assert!(has_file(&contract, SCRIPT));
}

#[test]
fn the_job_always_reports_and_reads_every_tracked_file() {
    let contract = render("conflictMarkers = true");
    let workflow = parse_yaml(content(&contract, WORKFLOW)).expect("the workflow parses");
    assert_eq!(workflow["name"], "CI: Conflict markers");
    let job = &workflow["jobs"]["conflict-markers"];
    assert_eq!(job["name"], "Conflict Markers", "the check context");
    assert_eq!(job["timeout-minutes"], 5);
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    for event in ["pull_request", "push"] {
        assert!(
            workflow["on"][event].get("paths").is_none(),
            "{event}: a required check must report on every pull request, so it cannot be path-filtered"
        );
    }
    let runs: Vec<&str> = job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["run"].as_str())
        .collect();
    assert_eq!(
        runs,
        ["bash .github/scripts/check-conflict-markers.sh --tracked"]
    );
}

#[test]
fn actionlint_passes_the_workflow() {
    let contract = render("conflictMarkers = true");
    let out = actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]);
    assert!(out.trim().is_empty(), "{out}");
}
