//! The workflows the package has given a new `name:`
//! ([ADR-0084](../../../docs/adr/0084-group-the-workflow-files-and-names-by-purpose.md)). GitHub matches `on.workflow_run.workflows`
//! by name and reports nothing when a name matches no workflow, so a listener of the repository's own that waits for an old name
//! would never run again. `check` fails on one, and `render` and `doctor` list each.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use crate::contract::{Contract, FileClass};
use crate::duplicates::own_workflows;
use crate::equality::parse_yaml;
use crate::manifest::read_manifest;

/// One `workflow_run` entry of the repository's own that names a workflow by an old name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    pub path: String,
    pub from: String,
    pub to: String,
}

fn workflow_name(workflow: &Value) -> Option<&str> {
    workflow.get("name")?.as_str()
}

/// The names `on.workflow_run.workflows` lists, which may be one string or a list.
fn listened(workflow: &Value) -> Vec<&str> {
    match workflow.pointer("/on/workflow_run/workflows") {
        Some(Value::String(name)) => vec![name],
        Some(Value::Array(names)) => names.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The listeners of the repository's own workflows that wait for an old name. A name that a workflow still has, such as one the
/// repository writes itself, is not old. A workflow file that does not parse is left to GitHub and `actionlint` to report.
#[must_use]
pub fn stale(contract: &Contract, root: &Path) -> Vec<Listener> {
    let renames: BTreeMap<&str, &str> = contract
        .renamed_workflows
        .iter()
        .flatten()
        .map(|r| (r.from.as_str(), r.to.as_str()))
        .collect();
    if renames.is_empty() {
        return Vec::new();
    }
    // What the scaffold renders, rendered before or is about to move is not the repository's own.
    let rendered = contract
        .files
        .iter()
        .filter(|f| f.class != FileClass::External);
    let mut theirs: BTreeSet<&str> = rendered.clone().map(|f| f.path.as_str()).collect();
    theirs.extend(contract.moves.iter().flatten().map(|m| m.from.as_str()));
    let manifest = read_manifest(root).ok();
    let own: Vec<(String, Value)> = own_workflows(root)
        .into_iter()
        .filter(|path| {
            !theirs.contains(path.as_str())
                && !manifest
                    .as_ref()
                    .is_some_and(|m| m.files.contains_key(path))
        })
        .filter_map(|path| {
            let text = std::fs::read_to_string(root.join(&path)).ok()?;
            Some((path, parse_yaml(&text).ok()?))
        })
        .collect();
    let package: Vec<Value> = rendered
        .filter_map(|f| parse_yaml(f.content.as_deref()?).ok())
        .collect();
    let names: BTreeSet<&str> = package
        .iter()
        .chain(own.iter().map(|(_, workflow)| workflow))
        .filter_map(workflow_name)
        .collect();
    let mut found = Vec::new();
    for (path, workflow) in &own {
        for name in listened(workflow) {
            if let Some(to) = renames.get(name)
                && !names.contains(name)
            {
                found.push(Listener {
                    path: path.clone(),
                    from: name.to_owned(),
                    to: (*to).to_owned(),
                });
            }
        }
    }
    found
}

/// One warning for each stale listener.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    stale(contract, root)
        .into_iter()
        .map(|l| {
            format!(
                "{} waits for the workflow \"{}\", which is now named \"{}\": it would never run again. Change the name under `on.workflow_run.workflows`",
                l.path, l.from, l.to
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::contract::{Mode, WorkflowRename};
    use crate::testutil::{contract_of, external, git_repo, owned};

    const RENDERED: &str = workflow_path!("scan-cargo-deny.yml");

    fn contract() -> Contract {
        let mut contract = contract_of(vec![
            owned(
                RENDERED,
                "name: \"Scan: cargo-deny\"\non: push\n",
                Mode::Regular,
            ),
            external(workflow_path!("release.yml")),
        ]);
        contract.renamed_workflows = Some(vec![WorkflowRename {
            from: "Cargo Deny".into(),
            to: "Scan: cargo-deny".into(),
        }]);
        contract
    }

    fn listener(names: &str) -> String {
        format!(
            "name: mine\non:\n  workflow_run:\n    workflows: {names}\n    types: [completed]\n"
        )
    }

    fn found(files: &[(&str, &str)]) -> Vec<String> {
        let repo = git_repo(files);
        stale(&contract(), &repo.root)
            .into_iter()
            .map(|l| format!("{} {} {}", l.path, l.from, l.to))
            .collect()
    }

    #[test]
    fn a_listener_of_an_old_name_is_found_as_a_list_or_a_string() {
        for names in ["[\"Cargo Deny\", other]", "Cargo Deny"] {
            assert_eq!(
                found(&[(workflow_path!("mine.yml"), &listener(names))]),
                [".github/workflows/mine.yml Cargo Deny Scan: cargo-deny"],
                "{names}"
            );
        }
    }

    #[test]
    fn the_cargo_dist_workflow_is_the_repositorys_own() {
        let text = listener("[\"Cargo Deny\"]");
        assert_eq!(found(&[(workflow_path!("release.yml"), &text)]).len(), 1);
    }

    #[test]
    fn a_listener_of_the_new_name_or_of_another_is_left_alone() {
        let text = listener("[\"Scan: cargo-deny\", Release]");
        assert!(found(&[(workflow_path!("mine.yml"), &text)]).is_empty());
    }

    #[test]
    fn a_name_the_repository_still_gives_a_workflow_is_not_old() {
        assert!(
            found(&[
                (workflow_path!("mine.yml"), &listener("[\"Cargo Deny\"]")),
                (workflow_path!("deny.yml"), "name: Cargo Deny\non: push\n"),
            ])
            .is_empty()
        );
    }

    #[test]
    fn what_the_scaffold_renders_is_not_checked() {
        assert!(found(&[(RENDERED, &listener("[\"Cargo Deny\"]"))]).is_empty());
    }

    #[test]
    fn the_warning_names_the_file_both_names_and_the_edit() {
        let repo = git_repo(&[(workflow_path!("mine.yml"), &listener("[\"Cargo Deny\"]"))]);
        let lines = warnings(&contract(), &repo.root);
        assert_eq!(lines.len(), 1);
        for part in [
            "mine.yml",
            "\"Cargo Deny\"",
            "\"Scan: cargo-deny\"",
            "on.workflow_run.workflows",
        ] {
            assert!(lines[0].contains(part), "{}", lines[0]);
        }
    }

    #[test]
    fn a_contract_with_no_rename_finds_nothing() {
        let repo = git_repo(&[(workflow_path!("mine.yml"), &listener("[\"Cargo Deny\"]"))]);
        assert!(stale(&contract_of(Vec::new()), &repo.root).is_empty());
    }
}
