//! The rulesets under `.github/rulesets` are inert files, imported by hand. This test keeps them parseable and keeps `protect-main.json`'s required
//! checks in step with the job names of `.github/workflows`: a renamed job must be renamed in the ruleset too, or a pull request waits for a check
//! that never reports.

use std::collections::BTreeSet;

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::root;
use serde_json::{Value, json};

fn ruleset(name: &str) -> Value {
    let path = root().join(".github/rulesets").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn rule_types(ruleset: &Value) -> Vec<String> {
    ruleset["rules"]
        .as_array()
        .expect("a ruleset has rules")
        .iter()
        .map(|r| r["type"].as_str().expect("a rule has a type").to_owned())
        .collect()
}

/// The job names of every workflow, which are the status check names a required check matches. A reusable workflow's check is named after the
/// caller job, so the caller's `name` is the one a ruleset must carry.
fn job_names() -> BTreeSet<String> {
    let dir = root().join(".github/workflows");
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(&dir)
        .expect("the workflows folder")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let doc = parse_yaml(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (id, job) in doc["jobs"].as_object().expect("a workflow has jobs") {
            names.insert(job["name"].as_str().unwrap_or(id).to_owned());
        }
    }
    names
}

#[test]
fn the_readme_lists_both_rulesets() {
    let readme = std::fs::read_to_string(root().join(".github/rulesets/README.md")).unwrap();
    for file in ["protect-main.json", "protect-all-tags.json"] {
        assert!(readme.contains(file), "{file} is not in the README");
    }
}

#[test]
fn protect_main_needs_a_pull_request_with_the_checks_the_workflows_produce() {
    let doc = ruleset("protect-main.json");
    assert_eq!(doc["target"], "branch");
    assert_eq!(
        doc["conditions"]["ref_name"]["include"],
        json!(["~DEFAULT_BRANCH"])
    );
    let types = rule_types(&doc);
    for wanted in [
        "deletion",
        "non_fast_forward",
        "pull_request",
        "required_status_checks",
    ] {
        assert!(types.contains(&wanted.to_owned()), "{wanted}: {types:?}");
    }

    let pull_request = doc["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["type"] == "pull_request")
        .unwrap();
    assert_eq!(
        pull_request["parameters"]["allowed_merge_methods"],
        json!(["squash"]),
        "the repository squash-merges"
    );

    let checks = doc["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["type"] == "required_status_checks")
        .unwrap();
    assert_eq!(
        checks["parameters"]["strict_required_status_checks_policy"], true,
        "a pull request must be up to date, which is what pr-auto-rebase keeps true"
    );
    let contexts: Vec<String> = checks["parameters"]["required_status_checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["context"].as_str().unwrap().to_owned())
        .collect();
    let mut unique = contexts.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique, contexts, "a check is listed twice");
    let names = job_names();
    for context in &contexts {
        assert!(
            names.contains(context),
            "\"{context}\" is required but no workflow has a job with that name; a renamed job must be renamed in protect-main.json too"
        );
    }
}

#[test]
fn protect_all_tags_restricts_creation_update_and_deletion() {
    let doc = ruleset("protect-all-tags.json");
    assert_eq!(doc["target"], "tag");
    assert_eq!(doc["conditions"]["ref_name"]["include"], json!(["~ALL"]));
    let types = rule_types(&doc);
    for wanted in ["creation", "update", "deletion"] {
        assert!(types.contains(&wanted.to_owned()), "{wanted}: {types:?}");
    }
    assert_eq!(
        doc["bypass_actors"],
        json!([]),
        "the release App is added by hand after the import; its actor id is not portable"
    );
}
