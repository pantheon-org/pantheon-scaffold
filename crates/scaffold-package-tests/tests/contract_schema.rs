//! Guards the producer side: the contract `pkl/Config.pkl` renders is the shape `contract.schema.json` declares.
//!
//! `parse_contract` already validates every rendered contract at run time, so this test is not the only gate. It exists so drift
//! between the schema and the package fails on the pull request that introduces it, even when no released consumer would render the
//! changed path, and so a property added to the schema cannot be forgotten by the package: the schema property the package does not
//! produce must be in `RUNNER_ONLY`, with its reason. `docs/contract-drift.md` is the page for the whole guard.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use scaffold_package_tests::pkg::{eval, read, root};
use serde_json::Value;

fn schema() -> Value {
    serde_json::from_str(&read("contract.schema.json")).expect("contract.schema.json is valid JSON")
}

/// The contract of this repository, evaluated once: two tests read it, and evaluating `scaffold.pkl` spawns pkl.
fn contract() -> Value {
    static CONTRACT: OnceLock<Value> = OnceLock::new();
    CONTRACT
        .get_or_init(|| {
            eval(&root().join("scaffold.pkl")).unwrap_or_else(|e| {
                panic!("scaffold.pkl does not evaluate and match the schema: {e}")
            })
        })
        .clone()
}

fn strings(value: Option<&Value>) -> BTreeSet<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|v| v.as_str().expect("a string").to_owned())
        .collect()
}

fn keys(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .expect("the contract is an object")
        .keys()
        .cloned()
        .collect()
}

/// The schema properties a local checkout cannot produce, each with the reason. The test below fails when the schema gains a
/// property that is not here and the package does not render it, and when the package starts rendering one of these (remove it
/// from this list then: the schema and the package agree, and the list must say so).
const RUNNER_ONLY: &[(&str, &str)] = &[
    (
        "packageUri",
        "Config.pkl sets it from the package:// URI the package is loaded from, which a local checkout does not have; \
         a released package always renders it",
    ),
    (
        "securityBuiltins",
        "the package has no list of Security-owned builtins yet (the imported tools such as code-quality and secret \
         detection); the runner's preflight already reads the field when a package emits it",
    ),
    (
        "duplicateIgnore",
        "Config.pkl renders it only when options.duplicateIgnore lists a file, and this repository's config ignores none; \
         the builtin_tools package test renders it",
    ),
    (
        "deprecations",
        "Config.pkl renders it only when the options set a deprecated option, and this repository sets none; \
         the issue_review package test renders it",
    ),
    (
        "moves",
        "Config.pkl renders it only when Moves.pkl declares a move of a present Builtin, and none is declared yet (ADR-0074); \
         the contract_drift and path_moves tests read and write it",
    ),
];

#[test]
fn the_package_renders_the_required_properties_and_none_the_schema_does_not_declare() {
    let contract = contract();
    let schema = schema();
    let written = keys(&contract);
    let declared = keys(&schema["properties"]);
    let unexpected: Vec<&String> = written.difference(&declared).collect();
    assert!(
        unexpected.is_empty(),
        "the package renders properties the schema does not declare: {unexpected:?}"
    );
    let required = strings(schema.get("required"));
    let missing: Vec<&String> = required.difference(&written).collect();
    assert!(
        missing.is_empty(),
        "the package does not render properties the schema requires: {missing:?}"
    );
}

#[test]
fn every_declared_property_is_either_rendered_or_listed_as_runner_only() {
    let contract = contract();
    let declared = keys(&schema()["properties"]);
    let written = keys(&contract);
    let not_rendered: BTreeSet<String> = declared.difference(&written).cloned().collect();
    let listed: BTreeSet<String> = RUNNER_ONLY
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    assert_eq!(
        not_rendered, listed,
        "every schema property the package does not render needs an entry in RUNNER_ONLY (and one it does render must not be listed)"
    );
    for (name, reason) in RUNNER_ONLY {
        assert!(
            !reason.is_empty(),
            "{name}: RUNNER_ONLY needs a reason, so the next reader knows why the gap is safe"
        );
    }
}
