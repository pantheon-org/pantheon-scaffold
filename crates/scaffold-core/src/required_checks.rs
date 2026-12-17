//! The warning for a required status check whose workflow is path-filtered. A workflow skipped by `on.pull_request.paths` creates no check
//! run, so a required check it produces never reports and the pull request waits forever. The package's own owned workflows use job-level
//! gating instead; this catches a repository ruleset or a Preset that pairs a required context with a filtered workflow. The `rulesets`
//! script checks the same condition in the workflow, and `doctor` reports it before the next upgrade.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use crate::equality::parse_yaml;

/// One required check that a path-filtered pull request workflow would fail to report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub ruleset_file: String,
    pub context: String,
    pub workflow_file: String,
    pub workflow_key: String,
}

#[cfg(test)]
fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("create parent");
    std::fs::write(path, text).expect("write file");
}

fn required_contexts(ruleset: &Value) -> Vec<String> {
    let mut contexts = Vec::new();
    if let Some(rules) = ruleset["rules"].as_array() {
        for rule in rules {
            if rule["type"] == "required_status_checks"
                && let Some(checks) = rule["parameters"]["required_status_checks"].as_array()
            {
                for check in checks {
                    if let Some(context) = check["context"].as_str() {
                        contexts.push(context.to_owned());
                    }
                }
            }
        }
    }
    contexts
}

/// The `on` mapping of a parsed workflow. The renderer quotes the key as `'on'`, and some parsers keep the quotes in the text, so
/// accept both spellings.
fn triggers(doc: &Value) -> Option<&Value> {
    doc.get("on").or_else(|| doc.get("'on'"))
}

/// Whether the workflow's pull-request trigger carries a non-empty `paths` or `paths-ignore` filter. An empty list is the documented
/// opt-out (`paths = []`), so it does not filter.
fn pull_request_is_path_filtered(doc: &Value) -> bool {
    let Some(triggers) = triggers(doc) else {
        return false;
    };
    for event in ["pull_request", "pull_request_target"] {
        let Some(trigger) = triggers.get(event) else {
            continue;
        };
        for key in ["paths", "paths-ignore"] {
            if let Some(list) = trigger.get(key).and_then(Value::as_array)
                && !list.is_empty()
            {
                return true;
            }
        }
    }
    false
}

/// Every status-check context a workflow can report: a job's `name` when it has one, otherwise its id.
fn job_contexts(doc: &Value) -> BTreeSet<String> {
    let mut contexts = BTreeSet::new();
    if let Some(jobs) = doc["jobs"].as_object() {
        for (id, job) in jobs {
            let context = job["name"].as_str().unwrap_or(id);
            contexts.insert(context.to_owned());
        }
    }
    contexts
}

fn workflow_key(file: &str) -> String {
    file.strip_suffix(".yml")
        .or_else(|| file.strip_suffix(".yaml"))
        .unwrap_or(file)
        .to_owned()
}

/// Every required context in `.github/rulesets/*.json` whose workflow under `.github/workflows/` is path-filtered on a pull request.
/// Results are deterministic: by ruleset file, context and workflow file.
pub fn findings(root: &Path) -> Vec<Finding> {
    let mut required: Vec<(String, String)> = Vec::new();
    let rulesets = root.join(".github/rulesets");
    if let Ok(entries) = std::fs::read_dir(&rulesets) {
        let mut names: Vec<_> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".json"))
            .collect();
        names.sort();
        for name in names {
            let Ok(text) = std::fs::read_to_string(rulesets.join(&name)) else {
                continue;
            };
            let Ok(doc) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            for context in required_contexts(&doc) {
                required.push((name.clone(), context));
            }
        }
    }
    if required.is_empty() {
        return Vec::new();
    }

    let workflows = root.join(".github/workflows");
    let mut filtered: Vec<(String, BTreeSet<String>)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&workflows) {
        let mut names: Vec<_> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".yml") || n.ends_with(".yaml"))
            .collect();
        names.sort();
        for name in names {
            let Ok(text) = std::fs::read_to_string(workflows.join(&name)) else {
                continue;
            };
            let Ok(doc) = parse_yaml(&text) else {
                continue;
            };
            if pull_request_is_path_filtered(&doc) {
                filtered.push((name, job_contexts(&doc)));
            }
        }
    }

    let mut found = Vec::new();
    for (ruleset_file, context) in required {
        for (workflow_file, contexts) in &filtered {
            if contexts.contains(&context) {
                found.push(Finding {
                    ruleset_file: ruleset_file.clone(),
                    context: context.clone(),
                    workflow_file: workflow_file.clone(),
                    workflow_key: workflow_key(workflow_file),
                });
            }
        }
    }
    found.sort_by(|a, b| {
        (&a.ruleset_file, &a.context, &a.workflow_file).cmp(&(
            &b.ruleset_file,
            &b.context,
            &b.workflow_file,
        ))
    });
    found.dedup();
    found
}

/// The warning for one finding, naming the required check, the ruleset file, the workflow file and the option that keeps it unfiltered.
pub fn warning(finding: &Finding) -> String {
    format!(
        "required check \"{}\" in .github/rulesets/{} comes from .github/workflows/{}, which is path-filtered on pull requests: a pull request outside its paths never reports it and waits forever. Set options.alwaysRun {{ \"{}\" }} in scaffold.pkl and re-render (or remove the paths filter)",
        finding.context, finding.ruleset_file, finding.workflow_file, finding.workflow_key
    )
}

/// The warnings for this repository: one per required context paired with a path-filtered workflow. Empty when there are no rulesets,
/// no workflows, or no such pairing.
pub fn warnings(root: &Path) -> Vec<String> {
    findings(root).iter().map(warning).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULESET: &str = r#"{
      "name": "Protect main",
      "target": "branch",
      "enforcement": "active",
      "rules": [
        { "type": "required_status_checks", "parameters": { "required_status_checks": [
          { "context": "Build, test, lint" }, { "context": "Shell tests" }
        ] } }
      ]
    }"#;

    const FILTERED: &str = r#"name: Rust CI
'on':
  pull_request:
    branches: [main]
    paths:
      - Cargo.toml
      - crates/**
jobs:
  build-test:
    name: Build, test, lint
    runs-on: ubuntu-latest
    steps: []
"#;

    const UNFILTERED: &str = r#"name: Shell tests
'on':
  pull_request:
    branches: [main]
jobs:
  shell-tests:
    name: Shell tests
    runs-on: ubuntu-latest
    steps: []
"#;

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/rulesets/protect-main.json", RULESET);
        put(dir.path(), ".github/workflows/shell-tests.yml", UNFILTERED);
        dir
    }

    #[test]
    fn a_required_context_in_a_path_filtered_workflow_is_a_warning_naming_the_file_and_the_option()
    {
        let dir = repo();
        put(dir.path(), ".github/workflows/rust-ci.yml", FILTERED);
        let found = findings(dir.path());
        assert_eq!(
            found,
            vec![Finding {
                ruleset_file: "protect-main.json".to_owned(),
                context: "Build, test, lint".to_owned(),
                workflow_file: "rust-ci.yml".to_owned(),
                workflow_key: "rust-ci".to_owned(),
            }]
        );
        let text = warning(&found[0]);
        assert!(
            text.contains("required check \"Build, test, lint\""),
            "{text}"
        );
        assert!(
            text.contains(".github/rulesets/protect-main.json"),
            "{text}"
        );
        assert!(text.contains(".github/workflows/rust-ci.yml"), "{text}");
        assert!(text.contains("options.alwaysRun { \"rust-ci\" }"), "{text}");
    }

    #[test]
    fn an_unfiltered_workflow_or_a_job_level_if_has_no_warning() {
        let dir = repo();
        put(
            dir.path(),
            ".github/workflows/rust-ci.yml",
            r#"name: Rust CI
'on':
  pull_request:
    branches: [main]
jobs:
  changes:
    runs-on: ubuntu-latest
    steps: []
  build-test:
    name: Build, test, lint
    needs: [changes]
    if: needs.changes.outputs.rust == 'true'
    runs-on: ubuntu-latest
    steps: []
"#,
        );
        assert!(findings(dir.path()).is_empty());
    }

    #[test]
    fn paths_ignore_is_a_filter_too_and_an_empty_paths_list_is_not() {
        let dir = repo();
        put(
            dir.path(),
            ".github/workflows/rust-ci.yml",
            r#"name: Rust CI
'on':
  pull_request:
    branches: [main]
    paths-ignore:
      - '**/*.md'
jobs:
  build-test:
    name: Build, test, lint
    runs-on: ubuntu-latest
    steps: []
"#,
        );
        assert_eq!(findings(dir.path()).len(), 1);
        put(
            dir.path(),
            ".github/workflows/rust-ci.yml",
            r#"name: Rust CI
'on':
  pull_request:
    branches: [main]
    paths: []
jobs:
  build-test:
    name: Build, test, lint
    runs-on: ubuntu-latest
    steps: []
"#,
        );
        assert!(findings(dir.path()).is_empty());
    }

    #[test]
    fn a_job_without_a_name_is_matched_by_its_id() {
        let dir = repo();
        put(
            dir.path(),
            ".github/rulesets/protect-main.json",
            r#"{
              "name": "Protect main",
              "target": "branch",
              "enforcement": "active",
              "rules": [
                { "type": "required_status_checks", "parameters": { "required_status_checks": [
                  { "context": "shell-tests" }
                ] } }
              ]
            }"#,
        );
        put(
            dir.path(),
            ".github/workflows/rust-ci.yml",
            r#"name: Rust CI
'on':
  pull_request:
    paths:
      - Cargo.toml
jobs:
  shell-tests:
    runs-on: ubuntu-latest
    steps: []
"#,
        );
        let found = findings(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].context, "shell-tests");
    }

    #[test]
    fn warnings_lists_the_required_check_of_a_path_filtered_workflow() {
        let dir = repo();
        put(dir.path(), ".github/workflows/rust-ci.yml", FILTERED);
        let found = findings(dir.path());
        assert_eq!(
            warnings(dir.path()),
            found.iter().map(warning).collect::<Vec<_>>()
        );
        assert_eq!(warnings(dir.path()).len(), 1);
    }

    #[test]
    fn no_rulesets_or_no_workflows_means_no_warnings() {
        let empty = tempfile::tempdir().unwrap();
        assert!(warnings(empty.path()).is_empty());
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/rulesets/protect-main.json", RULESET);
        assert!(warnings(dir.path()).is_empty());
    }
}
