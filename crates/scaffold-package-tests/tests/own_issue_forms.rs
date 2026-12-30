//! This repository's own issue forms: the form that proposes a Builtin (#1107), and its question on the enhancement form (#1032): `presets/issue-forms.pkl` adds it to the "Proposed change"
//! field, while the `issue-forms` Builtin stays unchanged for consumers.
//!
//! The form is found by the field it holds and the rule by the reference the form gives, so neither path is written here.

use std::sync::LazyLock;

use regex::Regex;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{eval, file, read, render, root};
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

/// The form for a new Builtin, which the `config.yml` of every consumer links to by this name.
const PROPOSAL: &str = ".github/ISSUE_TEMPLATE/propose-builtin.yml";

#[test]
fn the_link_consumers_get_names_the_proposal_form_and_this_repository_lists_the_form_itself() {
    let config = |contract: &Value| {
        file(contract, ".github/ISSUE_TEMPLATE/config.yml")["content"]
            .as_str()
            .expect("the config has content")
            .to_owned()
    };
    let name = PROPOSAL.rsplit('/').next().expect("a file name");
    let link = format!("/pantheon-org/pantheon-scaffold/issues/new?template={name}\n");
    assert!(config(&render("workflows-a")).contains(&link));
    let own = eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(config(&own), "blank_issues_enabled: false\n");
}

/// `Question` is the type `backlog check` asks no consumer impact or acceptance criteria of, so a proposal passes as it is filed; whoever
/// accepts it makes it a Feature with those sections.
#[test]
fn a_proposal_is_a_question_and_asks_for_the_need_the_users_the_search_and_any_local_version() {
    let form = parse_yaml(&read(PROPOSAL)).expect("the form parses");
    assert_eq!(form["type"], "Question");
    let asked: Vec<(&str, bool)> = form["body"]
        .as_array()
        .expect("a form has a body")
        .iter()
        .filter(|field| field["type"] != "markdown")
        .map(|field| {
            (
                field["id"].as_str().expect("a field has an id"),
                field["validations"]["required"] == true,
            )
        })
        .collect();
    assert_eq!(
        asked,
        [
            ("need", true),
            ("repositories", true),
            ("looked-at", true),
            ("local-version", false)
        ]
    );
}
