//! This repository's own question on the enhancement form (#1032): `presets/issue-forms.pkl` adds it to the "Proposed change"
//! field, while the `issue-forms` Builtin stays unchanged for consumers.
//!
//! The form is found by the field it holds and the rule by the reference the form gives, so neither path is written here.

use std::sync::LazyLock;

use regex::Regex;
use scaffold_package_tests::pkg::{eval, read, render, root};
use serde_json::Value;

/// How the question names the rule: a quoted heading, then the Markdown file that holds it.
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"see "(?<heading>[^"]+)" in (?<file>\S+\.md)\."#).expect("the pattern is valid")
});

/// The Proposed change field of the one form of a contract that has it, with its whitespace folded as YAML folds it.
fn proposed_change(contract: &Value) -> String {
    let fields: Vec<&str> = contract["files"]
        .as_array()
        .expect("a contract lists its files")
        .iter()
        .filter_map(|file| file["content"].as_str())
        .flat_map(|content| content.split("  - type: "))
        .filter(|field| field.contains("    id: proposed\n"))
        .collect();
    let [field] = fields[..] else {
        panic!("expected one Proposed change field: {fields:?}");
    };
    field.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn this_repository_points_the_proposed_change_field_to_a_rule_that_exists() {
    let contract = eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}"));
    let field = proposed_change(&contract);
    let reference = REFERENCE
        .captures(&field)
        .unwrap_or_else(|| panic!("no reference to a rule: {field}"));
    let heading = format!("## {}", &reference["heading"]);
    assert!(
        read(&reference["file"]).lines().any(|line| line == heading),
        "{} has no heading {heading:?}",
        &reference["file"]
    );
}

#[test]
fn the_issue_forms_builtin_does_not_give_consumers_the_question() {
    let field = proposed_change(&render("workflows-a"));
    assert!(!REFERENCE.is_match(&field), "{field}");
}
