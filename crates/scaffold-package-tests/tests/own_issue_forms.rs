//! This repository's own question on the enhancement form (#1032): `presets/issue-forms.pkl` adds it to the "Proposed change"
//! field, while the `issue-forms` Builtin stays unchanged for consumers.

use std::sync::LazyLock;

use scaffold_package_tests::pkg::{content, eval, render, root};
use serde_json::Value;

const ENHANCEMENT: &str = ".github/ISSUE_TEMPLATE/enhancement.yml";
const RULE: &str = ".agents/rules/consumer-impact.md";

static ROOT_CONTRACT: LazyLock<Value> =
    LazyLock::new(|| eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}")));

#[test]
fn this_repository_points_the_proposed_change_field_to_the_rule() {
    let form = content(&ROOT_CONTRACT, ENHANCEMENT);
    let proposed = form
        .split("  - type: ")
        .find(|field| field.contains("id: proposed\n"))
        .unwrap_or_else(|| panic!("no proposed field: {form}"));
    assert!(proposed.contains(RULE), "{proposed}");
    assert_eq!(form.matches(RULE).count(), 1, "{form}");
}

#[test]
fn the_issue_forms_builtin_does_not_give_consumers_the_question() {
    let contract = render("workflows-a");
    let form = content(&contract, ENHANCEMENT);
    assert!(form.contains("id: proposed\n"), "{form}");
    assert!(!form.contains(RULE), "{form}");
}
