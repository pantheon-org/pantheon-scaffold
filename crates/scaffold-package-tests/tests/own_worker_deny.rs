//! This repository's own check of the reporter Worker's lockfile (#683): `presets/reporter-worker-deny.pkl` adds a step to the
//! required Cargo Deny job that runs cargo-deny in `crates/scaffold-reporter-worker`, which is its own workspace and lockfile,
//! while the `cargo-deny` Builtin stays unchanged for consumers.

use scaffold_core::workflow_path;
use std::sync::LazyLock;

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{content, eval, render, root};
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("scan-cargo-deny.yml");
const WORKER: &str = "crates/scaffold-reporter-worker";

static ROOT_CONTRACT: LazyLock<Value> =
    LazyLock::new(|| eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}")));

fn steps(contract: &Value) -> Vec<Value> {
    let workflow = parse_yaml(content(contract, WORKFLOW)).expect("the workflow parses");
    workflow["jobs"]["cargo-deny"]["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("the cargo-deny job has no steps: {workflow}"))
        .clone()
}

#[test]
fn this_repository_checks_the_worker_lockfile_right_after_the_root_one() {
    let steps = steps(&ROOT_CONTRACT);
    let [.., root_check, worker_check] = steps.as_slice() else {
        panic!("the cargo-deny job has fewer than two steps: {steps:?}");
    };
    assert_eq!(root_check["name"], "Check dependencies", "{steps:?}");
    assert_eq!(
        *worker_check,
        json!({
            "name": "Check the reporter Worker's dependencies",
            "if": "${{ !cancelled() }}",
            "working-directory": WORKER,
            "run": "bash ../../.github/scripts/cargo-deny.sh",
        })
    );
}

#[test]
fn the_cargo_deny_builtin_does_not_give_consumers_the_worker_step() {
    let steps = steps(&render("slice"));
    assert!(
        steps.iter().any(|s| s["name"] == "Check dependencies"),
        "the slice fixture renders the cargo-deny job: {steps:?}"
    );
    assert!(
        steps.iter().all(|s| s["working-directory"] != WORKER),
        "{steps:?}"
    );
}
