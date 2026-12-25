//! The warnings for a repository's required status checks. A workflow skipped by `on.pull_request.paths` creates no check run, so a
//! required check it produces never reports and the pull request waits forever. The package's own owned workflows use job-level gating
//! instead; this catches a repository ruleset or a Preset that pairs a required context with a filtered workflow. A required check that
//! no job produces at all, because a job was removed or renamed, waits forever the same way. The `rulesets` script checks the same two
//! conditions after a merge, and `doctor` reports them before a pull request.

use std::collections::BTreeSet;
use std::path::Path;

use crate::contract::Contract;
use serde_json::Value;

use crate::equality::parse_yaml;

/// The GitHub App id of GitHub Actions. A required check with another `integration_id` is reported by that App, not by a workflow.
const GITHUB_ACTIONS_APP_ID: u64 = 15368;

/// One required check that a path-filtered pull request workflow would fail to report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub ruleset_file: String,
    pub context: String,
    pub workflow_file: String,
    pub workflow_key: String,
}

/// One required check that no job of any workflow produces, so a pull request waits for it forever.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unproduced {
    pub ruleset_file: String,
    pub context: String,
}

/// A required status check of a ruleset: its context and, when the ruleset pins one, the App that must report it.
#[derive(Debug)]
struct RequiredCheck {
    context: String,
    integration_id: Option<u64>,
}

#[cfg(test)]
fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("create parent");
    std::fs::write(path, text).expect("write file");
}

fn required_checks(ruleset: &Value) -> Vec<RequiredCheck> {
    let mut checks = Vec::new();
    if let Some(rules) = ruleset["rules"].as_array() {
        for rule in rules {
            if rule["type"] == "required_status_checks"
                && let Some(list) = rule["parameters"]["required_status_checks"].as_array()
            {
                for check in list {
                    if let Some(context) = check["context"].as_str() {
                        checks.push(RequiredCheck {
                            context: context.to_owned(),
                            integration_id: check["integration_id"].as_u64(),
                        });
                    }
                }
            }
        }
    }
    checks
}

/// The file names in `dir` that end in one of `suffixes`, sorted. Empty when the folder cannot be read.
fn file_names(dir: &Path, suffixes: &[&str]) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| suffixes.iter().any(|s| n.ends_with(s)))
        .collect();
    names.sort();
    names
}

/// Every ruleset under `.github/rulesets/` that parses as JSON, by file name.
fn ruleset_docs(root: &Path) -> Vec<(String, Value)> {
    let dir = root.join(".github/rulesets");
    file_names(&dir, &[".json"])
        .into_iter()
        .filter_map(|name| {
            let text = std::fs::read_to_string(dir.join(&name)).ok()?;
            let doc = serde_json::from_str::<Value>(&text).ok()?;
            Some((name, doc))
        })
        .collect()
}

/// Every workflow under `.github/workflows/` by file name, with its parsed document, or `None` for a file that cannot be read or
/// parsed. `None` overall when the folder does not exist.
fn workflow_docs(root: &Path) -> Option<Vec<(String, Option<Value>)>> {
    let dir = root.join(".github/workflows");
    if !dir.is_dir() {
        return None;
    }
    Some(
        file_names(&dir, &[".yml", ".yaml"])
            .into_iter()
            .map(|name| {
                let doc = std::fs::read_to_string(dir.join(&name))
                    .ok()
                    .and_then(|text| parse_yaml(&text).ok());
                (name, doc)
            })
            .collect(),
    )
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

/// The literal parts of a job name, split where a `${{ }}` expression stands. An expression can render as any text, so a context
/// matches the name when it holds the parts in order with any text between them.
fn literal_parts(name: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = name;
    while let Some(start) = rest.find("${{") {
        parts.push(rest[..start].to_owned());
        rest = rest[start..]
            .find("}}")
            .map_or("", |end| &rest[start + end + 2..]);
    }
    parts.push(rest.to_owned());
    parts
}

/// The context patterns a workflow's jobs can report, as literal parts with any text between them. A job reports its `name`, or its
/// id when it has none; a matrix job also reports that followed by ` (<matrix values>)`; a job that calls a reusable workflow reports
/// `<name> / <called job>` instead.
fn job_patterns(doc: &Value) -> Vec<Vec<String>> {
    let mut patterns = Vec::new();
    let Some(jobs) = doc["jobs"].as_object() else {
        return patterns;
    };
    for (id, job) in jobs {
        let parts = literal_parts(job["name"].as_str().unwrap_or(id));
        if job.get("uses").is_some() {
            patterns.push(followed_by(parts, " / ", ""));
            continue;
        }
        if job.get("strategy").and_then(|s| s.get("matrix")).is_some() {
            patterns.push(followed_by(parts.clone(), " (", ")"));
        }
        patterns.push(parts);
    }
    patterns
}

/// `parts` followed by `open`, any text, then `close`.
fn followed_by(mut parts: Vec<String>, open: &str, close: &str) -> Vec<String> {
    if let Some(last) = parts.last_mut() {
        last.push_str(open);
    }
    parts.push(close.to_owned());
    parts
}

/// Whether `text` holds the literal `parts` in order, the first at its start and the last at its end, with any text between them.
fn matches(parts: &[String], text: &str) -> bool {
    let Some((first, rest)) = parts.split_first() else {
        return false;
    };
    let Some(mut remaining) = text.strip_prefix(first.as_str()) else {
        return false;
    };
    let Some((last, middle)) = rest.split_last() else {
        return remaining.is_empty();
    };
    for part in middle {
        let Some(at) = remaining.find(part.as_str()) else {
            return false;
        };
        remaining = &remaining[at + part.len()..];
    }
    remaining.ends_with(last.as_str())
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
    let required: Vec<(String, String)> = ruleset_docs(root)
        .into_iter()
        .flat_map(|(name, doc)| {
            required_checks(&doc)
                .into_iter()
                .map(move |check| (name.clone(), check.context))
        })
        .collect();
    if required.is_empty() {
        return Vec::new();
    }
    let filtered: Vec<(String, BTreeSet<String>)> = workflow_docs(root)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(name, doc)| doc.map(|doc| (name, doc)))
        .filter(|(_, doc)| pull_request_is_path_filtered(doc))
        .map(|(name, doc)| {
            let contexts = job_contexts(&doc);
            (name, contexts)
        })
        .collect();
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

/// The commit status a workflow posts where no job carries its name: the agent-policy gate judges a pull request from the default
/// branch and posts `Agent Policy` on the head (ADR-0077).
fn status_pattern(workflow: &Value) -> Option<Vec<String>> {
    let gate = workflow["jobs"].as_object()?.values().any(|job| {
        job["steps"].as_array().into_iter().flatten().any(|step| {
            step["run"]
                .as_str()
                .is_some_and(|run| run.contains(".github/scripts/agent-policy-gate.sh"))
        })
    });
    gate.then(|| vec!["Agent Policy".to_owned()])
}

/// Every required context in `.github/rulesets/*.json` that no job of any workflow under `.github/workflows/` produces, by ruleset
/// file and context. A context another App reports (an `integration_id` other than GitHub Actions') is left out. Empty when there is
/// no workflows folder or a workflow does not parse, because then the jobs are not known.
pub fn unproduced(root: &Path) -> Vec<Unproduced> {
    let Some(workflows) = workflow_docs(root) else {
        return Vec::new();
    };
    let Some(docs) = workflows
        .into_iter()
        .map(|(_, doc)| doc)
        .collect::<Option<Vec<Value>>>()
    else {
        return Vec::new();
    };
    let patterns: Vec<Vec<String>> = docs
        .iter()
        .flat_map(job_patterns)
        .chain(docs.iter().filter_map(status_pattern))
        .collect();
    let mut found = Vec::new();
    for (ruleset_file, doc) in ruleset_docs(root) {
        for check in required_checks(&doc) {
            let other_app = check
                .integration_id
                .is_some_and(|id| id != GITHUB_ACTIONS_APP_ID);
            if !other_app && !patterns.iter().any(|p| matches(p, &check.context)) {
                found.push(Unproduced {
                    ruleset_file: ruleset_file.clone(),
                    context: check.context,
                });
            }
        }
    }
    found.sort();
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

/// The warning for a required check no job produces, naming the check and the ruleset file, and how to resolve it.
pub fn unproduced_warning(found: &Unproduced) -> String {
    format!(
        "required check \"{}\" in .github/rulesets/{} is produced by no job in .github/workflows: a job was removed or renamed, so pull requests wait for it. Remove it from the ruleset or restore the job (if an App reports it, set its integration_id)",
        found.context, found.ruleset_file
    )
}

/// The warnings for this repository: one per required context paired with a path-filtered workflow, then one per required context
/// no job produces. Empty when there are no rulesets, no workflows, or neither case.
pub fn warnings(root: &Path, contract: Option<&Contract>) -> Vec<String> {
    findings(root)
        .into_iter()
        .map(|mut finding| {
            if let Some(key) = contract.and_then(|c| c.moved_workflow_key(&finding.workflow_file)) {
                key.clone_into(&mut finding.workflow_key);
            }
            warning(&finding)
        })
        .chain(unproduced(root).iter().map(unproduced_warning))
        .collect()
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
        put(
            dir.path(),
            ".github/workflows/ci-shell-tests.yml",
            UNFILTERED,
        );
        dir
    }

    #[test]
    fn a_required_context_in_a_path_filtered_workflow_is_a_warning_naming_the_file_and_the_option()
    {
        let dir = repo();
        put(dir.path(), ".github/workflows/ci-rust.yml", FILTERED);
        let found = findings(dir.path());
        assert_eq!(
            found,
            vec![Finding {
                ruleset_file: "protect-main.json".to_owned(),
                context: "Build, test, lint".to_owned(),
                workflow_file: "ci-rust.yml".to_owned(),
                workflow_key: "ci-rust".to_owned(),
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
        assert!(text.contains(".github/workflows/ci-rust.yml"), "{text}");
        assert!(text.contains("options.alwaysRun { \"ci-rust\" }"), "{text}");
    }

    #[test]
    fn a_renamed_workflow_is_named_by_its_key_which_is_the_name_it_moved_from() {
        let dir = repo();
        put(dir.path(), ".github/workflows/ci-rust.yml", FILTERED);
        let mut contract = crate::testutil::contract_of(Vec::new());
        contract.moves = Some(vec![crate::contract::FileMove {
            from: ".github/workflows/rust-ci.yml".to_owned(),
            to: ".github/workflows/ci-rust.yml".to_owned(),
            since: "0.12.0".to_owned(),
            reason: "grouped".to_owned(),
            manual: None,
        }]);
        let lines = warnings(dir.path(), Some(&contract));
        assert!(
            lines[0].contains("options.alwaysRun { \"rust-ci\" }"),
            "{lines:?}"
        );
    }

    #[test]
    fn an_unfiltered_workflow_or_a_job_level_if_has_no_warning() {
        let dir = repo();
        put(
            dir.path(),
            ".github/workflows/ci-rust.yml",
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
            ".github/workflows/ci-rust.yml",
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
            ".github/workflows/ci-rust.yml",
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
            ".github/workflows/ci-rust.yml",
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
        put(dir.path(), ".github/workflows/ci-rust.yml", FILTERED);
        let found = findings(dir.path());
        assert_eq!(
            warnings(dir.path(), None),
            found.iter().map(warning).collect::<Vec<_>>()
        );
        assert_eq!(warnings(dir.path(), None).len(), 1);
    }

    /// A ruleset requiring each of `checks`, written as the JSON objects of `required_status_checks`.
    fn ruleset_requiring(checks: &str) -> String {
        format!(
            r#"{{
              "name": "Protect main",
              "target": "branch",
              "enforcement": "active",
              "rules": [
                {{ "type": "required_status_checks", "parameters": {{ "required_status_checks": [ {checks} ] }} }}
              ]
            }}"#
        )
    }

    /// The contexts `unproduced` reports for a repository with one ruleset requiring `checks` and one workflow `workflow`.
    fn unproduced_contexts(checks: &str, workflow: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            ".github/rulesets/protect-main.json",
            &ruleset_requiring(checks),
        );
        put(dir.path(), ".github/workflows/ci.yml", workflow);
        unproduced(dir.path())
            .into_iter()
            .map(|u| u.context)
            .collect()
    }

    #[test]
    fn a_required_context_no_job_produces_is_a_warning_naming_the_ruleset() {
        let dir = repo();
        let found = unproduced(dir.path());
        assert_eq!(
            found,
            vec![Unproduced {
                ruleset_file: "protect-main.json".to_owned(),
                context: "Build, test, lint".to_owned(),
            }]
        );
        let text = unproduced_warning(&found[0]);
        assert_eq!(
            text,
            "required check \"Build, test, lint\" in .github/rulesets/protect-main.json is produced by no job in .github/workflows: a job was removed or renamed, so pull requests wait for it. Remove it from the ruleset or restore the job (if an App reports it, set its integration_id)"
        );
        assert_eq!(warnings(dir.path(), None), vec![text]);
    }

    #[test]
    fn the_gates_commit_status_is_produced_by_the_workflow_that_runs_its_script() {
        let gate = r"name: Agent Policy
'on': workflow_run
jobs:
  agent-policy:
    name: Judge the pull request
    runs-on: ubuntu-latest
    steps:
      - run: bash .github/scripts/agent-policy-gate.sh
";
        let required = r#"{ "context": "Agent Policy" }"#;
        assert!(unproduced_contexts(required, gate).is_empty());
        let other = gate.replace("agent-policy-gate.sh", "other.sh");
        assert_eq!(unproduced_contexts(required, &other), ["Agent Policy"]);
    }

    #[test]
    fn a_context_is_produced_by_a_named_job_or_by_an_unnamed_jobs_id_in_any_workflow() {
        let workflow = r#"name: CI
'on': pull_request
jobs:
  first:
    name: First check
    runs-on: ubuntu-latest
    steps: []
  second-job:
    runs-on: ubuntu-latest
    steps: []
"#;
        assert!(
            unproduced_contexts(
                r#"{ "context": "First check" }, { "context": "second-job" }"#,
                workflow
            )
            .is_empty()
        );
        assert_eq!(
            unproduced_contexts(r#"{ "context": "first" }"#, workflow),
            vec!["first"],
            "a named job reports its name, not its id"
        );
    }

    #[test]
    fn an_expression_in_a_job_name_matches_any_text_and_the_rest_matches_literally() {
        let workflow = r#"name: CI
'on': pull_request
jobs:
  test:
    name: Features (Rust) [${{ matrix.os }}] on ${{ matrix.target }}
    runs-on: ubuntu-latest
    steps: []
"#;
        assert!(
            unproduced_contexts(
                r#"{ "context": "Features (Rust) [linux] on x86_64" }"#,
                workflow
            )
            .is_empty()
        );
        assert_eq!(
            unproduced_contexts(
                r#"{ "context": "Features (Go) [linux] on x86_64" }"#,
                workflow
            ),
            vec!["Features (Go) [linux] on x86_64"]
        );
    }

    #[test]
    fn a_matrix_job_also_produces_its_name_or_id_followed_by_the_matrix_values() {
        let workflow = r#"name: CI
'on': pull_request
jobs:
  test:
    strategy:
      matrix:
        os: [ubuntu-latest, macos-latest]
    runs-on: ${{ matrix.os }}
    steps: []
"#;
        assert!(
            unproduced_contexts(r#"{ "context": "test (ubuntu-latest)" }"#, workflow).is_empty()
        );
        assert_eq!(
            unproduced_contexts(r#"{ "context": "testing (ubuntu-latest)" }"#, workflow),
            vec!["testing (ubuntu-latest)"]
        );
    }

    #[test]
    fn a_middle_part_is_consumed_before_the_last_part_is_matched() {
        let parts: Vec<String> = ["x", "b", "b"].iter().map(|p| (*p).to_owned()).collect();
        assert!(matches(&parts, "x-b-b"));
        assert!(
            !matches(&parts, "x..b"),
            "the one b is the middle part, so none is left for the last"
        );
    }

    #[test]
    fn a_job_that_calls_a_reusable_workflow_produces_its_name_followed_by_a_slash() {
        let workflow = r#"name: CI
'on': pull_request
jobs:
  call:
    name: Release
    uses: ./.github/workflows/release.yml
"#;
        assert!(unproduced_contexts(r#"{ "context": "Release / build" }"#, workflow).is_empty());
        assert_eq!(
            unproduced_contexts(r#"{ "context": "Release" }"#, workflow),
            vec!["Release"]
        );
    }

    #[test]
    fn a_context_another_app_reports_is_skipped_and_one_github_actions_reports_is_not() {
        let workflow = r#"name: CI
'on': pull_request
jobs:
  build:
    runs-on: ubuntu-latest
    steps: []
"#;
        assert!(
            unproduced_contexts(
                r#"{ "context": "CodeQL", "integration_id": 57789 }"#,
                workflow
            )
            .is_empty()
        );
        assert_eq!(
            unproduced_contexts(
                r#"{ "context": "lint", "integration_id": 15368 }, { "context": "test" }"#,
                workflow
            ),
            vec!["lint", "test"]
        );
    }

    #[test]
    fn a_workflow_indented_by_four_spaces_is_read() {
        let workflow = "name: CI\n'on': pull_request\njobs:\n    build:\n        name: Build\n        runs-on: ubuntu-latest\n        steps: []\n";
        assert!(unproduced_contexts(r#"{ "context": "Build" }"#, workflow).is_empty());
    }

    #[test]
    fn a_workflow_that_does_not_parse_stops_the_unproduced_check_but_not_the_filter_check() {
        let dir = repo();
        put(
            dir.path(),
            ".github/workflows/broken.yml",
            "jobs: [unclosed\n",
        );
        assert!(unproduced(dir.path()).is_empty());
        put(dir.path(), ".github/workflows/ci-rust.yml", FILTERED);
        assert_eq!(findings(dir.path()).len(), 1);
    }

    #[test]
    fn no_workflows_folder_means_no_unproduced_warning() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/rulesets/protect-main.json", RULESET);
        assert!(unproduced(dir.path()).is_empty());
    }

    #[test]
    fn no_rulesets_or_no_workflows_means_no_warnings() {
        let empty = tempfile::tempdir().unwrap();
        assert!(warnings(empty.path(), None).is_empty());
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/rulesets/protect-main.json", RULESET);
        assert!(warnings(dir.path(), None).is_empty());
    }
}
