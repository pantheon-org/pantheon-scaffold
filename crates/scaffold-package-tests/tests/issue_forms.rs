//! The `issue-forms` builtin: the five forms, the `config.yml` that turns the blank issue off, and the two options.
//!
//! GitHub reads the forms from the default branch and applies them to the web UI only, so the tests pin the file set, the section names that
//! carry the house shape, and the labels `sync-labels` creates. `gh issue create` does not read the forms; `.agents/rules/issues.md` says which
//! headings it writes instead.

use regex::Regex;
use scaffold_package_tests::presence::{COMPOSITION, eval_config, render};
use std::collections::BTreeMap;
use std::sync::LazyLock;

const FORMS: [(&str, &str, &str); 5] = [
    ("bug_report.yml", "Bug report", "bug"),
    ("enhancement.yml", "Enhancement or gap", "enhancement"),
    ("spike.yml", "Spike or investigation", "enhancement"),
    ("documentation.yml", "Documentation", "documentation"),
    ("question.yml", "Question", "question"),
];

const DIR: &str = ".github/ISSUE_TEMPLATE/";

static FULL: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| render(&[], ""));

fn form(name: &str) -> &'static str {
    FULL.get(&format!("{DIR}{name}"))
        .unwrap_or_else(|| panic!("the render has no {name}"))
}

fn with_options(extra: &str) -> BTreeMap<String, String> {
    render(&[], extra)
}

fn error_of(without: &[&str], extra: &str) -> String {
    eval_config(without, extra, COMPOSITION, "").expect_err("the render is refused")
}

#[test]
fn every_form_and_the_config_that_disables_blank_issues_are_rendered() {
    for (file, _, _) in FORMS {
        assert!(FULL.contains_key(&format!("{DIR}{file}")), "{file}");
    }
    assert_eq!(
        FULL[&format!("{DIR}config.yml")],
        "blank_issues_enabled: false\n"
    );
}

#[test]
fn the_enhancement_form_is_the_house_shape_with_the_three_sections_required_and_in_order() {
    let text = form("enhancement.yml");
    let gap = text.find("label: Gap").expect("a Gap field");
    let evidence = text.find("label: Evidence").expect("an Evidence field");
    let proposed = text
        .find("label: Proposed change")
        .expect("a Proposed change field");
    assert!(gap < evidence && evidence < proposed, "{text}");
    for id in ["gap", "evidence", "proposed"] {
        let field = text
            .split(&format!("id: {id}"))
            .nth(1)
            .unwrap_or_else(|| panic!("a {id} field"));
        assert!(
            field
                .split("- type:")
                .next()
                .unwrap()
                .contains("required: true"),
            "{id} is required"
        );
    }
}

#[test]
fn every_form_starts_with_a_label_that_sync_labels_creates() {
    let labels = &FULL[".github/labels.txt"];
    for (file, _, label) in FORMS {
        assert!(
            form(file).contains(&format!("labels: [\"{label}\"]")),
            "{file} starts with {label}"
        );
        assert!(
            labels.lines().any(|l| l.starts_with(&format!("{label}|"))),
            "{file}: .github/labels.txt has no {label} line"
        );
    }
}

#[test]
fn every_field_id_is_unique_inside_its_form() {
    let ids = Regex::new(r"(?m)^    id: ([a-z_]+)$").unwrap();
    for (file, _, _) in FORMS {
        let text = form(file);
        let found: Vec<&str> = ids
            .captures_iter(text)
            .map(|c| c.get(1).unwrap().as_str())
            .collect();
        let mut unique = found.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(found.len(), unique.len(), "{file}");
        assert!(!found.is_empty(), "{file}");
    }
}

#[test]
fn the_blank_issue_is_off_by_default_and_the_option_turns_it_on() {
    let on = with_options("blankIssues = true");
    assert_eq!(
        on[&format!("{DIR}config.yml")],
        "blank_issues_enabled: true\n"
    );
}

#[test]
fn issue_components_add_the_affected_part_dropdown_to_every_form_and_the_default_has_none() {
    for (file, _, _) in FORMS {
        assert!(!form(file).contains("id: component"), "{file}");
    }
    let with = with_options("issueComponents { \"crates/a\"; \"docs\" }");
    for (file, _, _) in FORMS {
        let text = &with[&format!("{DIR}{file}")];
        assert!(text.contains("id: component"), "{file}");
        assert!(text.contains("multiple: true"), "{file}");
        assert!(text.contains("        - \"crates/a\"\n"), "{file}");
        assert!(text.contains("        - \"docs\"\n"), "{file}");
    }
}

#[test]
fn component_names_are_quoted_so_a_colon_or_hash_cannot_break_the_yaml() {
    let with = with_options("issueComponents { \"a: b\"; \"x # y\" }");
    let text = &with[&format!("{DIR}bug_report.yml")];
    assert!(text.contains("        - \"a: b\"\n"), "{text}");
    assert!(text.contains("        - \"x # y\"\n"), "{text}");
}

#[test]
fn a_component_with_a_quote_a_backslash_or_a_newline_is_an_error() {
    for bad in ["a \\\"b\\\"", "a \\\\ b", "a\\nb"] {
        let error = error_of(&[], &format!("issueComponents {{ \"{bad}\" }}"));
        assert!(
            error.contains("options.issueComponents has a double quote, a backslash or a newline"),
            "{bad}: {error}"
        );
    }
}

#[test]
fn a_component_list_or_a_blank_issue_setting_with_the_builtin_left_out_is_an_error() {
    assert!(
        error_of(&["issue-forms"], "issueComponents { \"a\" }").contains(
            "options.issueComponents is set but options.without leaves out \"issue-forms\""
        )
    );
    assert!(
        error_of(&["issue-forms"], "blankIssues = true")
            .contains("options.blankIssues is true but options.without leaves out \"issue-forms\"")
    );
}

#[test]
fn an_empty_or_repeated_component_is_an_error() {
    assert!(
        error_of(&[], "issueComponents { \"\" }")
            .contains("options.issueComponents has an empty entry")
    );
    assert!(
        error_of(&[], "issueComponents { \"a\"; \"a\" }")
            .contains("options.issueComponents lists a part more than once: a")
    );
}
