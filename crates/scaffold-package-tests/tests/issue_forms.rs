//! The `issue-forms` builtin: the five forms, the `config.yml` that turns the blank issue off and links to the form for a new Builtin, and the two options.
//!
//! GitHub reads the forms from the default branch and applies them to the web UI only, so the tests pin the file set, the section names that
//! carry the house shape, and the issue type each form sets. `gh issue create` does not read the forms; `.agents/skills/issue/SKILL.md` says which
//! headings it writes instead.

use regex::Regex;
use scaffold_package_tests::pkg::{raw_eval, root};
use scaffold_package_tests::presence::{COMPOSITION, eval_config, render};
use scaffold_package_tests::repo::temp_dir;
use std::collections::BTreeMap;
use std::sync::LazyLock;

const FORMS: [(&str, &str, &str); 5] = [
    ("bug_report.yml", "Bug report", "Bug"),
    ("enhancement.yml", "Enhancement or gap", "Feature"),
    ("spike.yml", "Spike or investigation", "Spike"),
    ("documentation.yml", "Documentation", "Documentation"),
    ("question.yml", "Question", "Question"),
];

/// The link to pantheon-scaffold's form for a new Builtin, which every repository's `config.yml` carries.
const LINK: &str = "contact_links:
  - name: Propose a Builtin for pantheon-scaffold
    url: https://github.com/pantheon-org/pantheon-scaffold/issues/new?template=propose-builtin.yml
    about: For a check, workflow or tool that other repositories would use too. Opens a form in the pantheon-scaffold repository.
";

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
    for (file, ..) in FORMS {
        assert!(FULL.contains_key(&format!("{DIR}{file}")), "{file}");
    }
    assert_eq!(
        FULL[&format!("{DIR}config.yml")],
        format!("blank_issues_enabled: false\n{LINK}")
    );
}

#[test]
fn a_preset_using_amend_context_on_a_form_fails_and_names_amend_file() {
    let dir = temp_dir();
    let path = dir.path().join("scaffold.pkl");
    std::fs::write(
        &path,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\nimport \"file://{root}/pkl/GenFiles.pkl\"\nimport \"file://{root}/pkl/Presets.pkl\"\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\" }}\nfiles = Presets.amendContext(Builtins.workflowFiles(options), \".github/ISSUE_TEMPLATE/config.yml\", new Mapping {{ [\"blank_issues\"] = \"true\" }})\n",
            root = root().display()
        ),
    )
    .unwrap();
    let error = raw_eval(&path).expect_err("the render is refused");
    assert!(
        error.contains(
            "preset: file \".github/ISSUE_TEMPLATE/config.yml\" is not a template, so it has no context. Change its content with amendFile, or replace the file."
        ),
        "{error}"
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
fn the_bug_and_enhancement_forms_require_acceptance_criteria_and_conditions_of_satisfaction() {
    for file in ["bug_report.yml", "enhancement.yml"] {
        let text = form(file);
        for (id, label) in [
            ("acceptance", "Acceptance criteria"),
            ("conditions", "Conditions of satisfaction"),
        ] {
            let field = text
                .split(&format!("id: {id}"))
                .nth(1)
                .unwrap_or_else(|| panic!("{file} has a {id} field"));
            let block = field
                .split("- type:")
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            assert!(
                block.contains(&format!("label: {label}")),
                "{file} {id} has the label {label}"
            );
            assert!(
                block.contains("validations: required: true"),
                "{file} {id} is required"
            );
        }
    }
    for file in ["spike.yml", "documentation.yml", "question.yml"] {
        let text = form(file);
        assert!(!text.contains("id: acceptance"), "{file}");
        assert!(!text.contains("id: conditions"), "{file}");
    }
}

#[test]
fn every_form_sets_its_native_type_and_no_label() {
    for (file, _, kind) in FORMS {
        assert!(
            form(file).contains(&format!("type: {kind}")),
            "{file} sets the type {kind}"
        );
        assert!(!form(file).contains("labels:"), "{file} sets no label");
    }
}

#[test]
fn every_field_id_is_unique_inside_its_form() {
    let ids = Regex::new(r"(?m)^    id: ([a-z_]+)$").unwrap();
    for (file, ..) in FORMS {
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
        format!("blank_issues_enabled: true\n{LINK}")
    );
}

#[test]
fn issue_components_add_the_affected_part_dropdown_to_every_form_and_the_default_has_none() {
    for (file, ..) in FORMS {
        assert!(!form(file).contains("id: component"), "{file}");
    }
    let with = with_options("issueComponents { \"crates/a\"; \"docs\" }");
    for (file, ..) in FORMS {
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
