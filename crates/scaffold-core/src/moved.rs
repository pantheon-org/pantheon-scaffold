//! Workflow files a recipe moved into one merged file (#579, ADR-0048). A render deletes the separate file it rendered before. One that
//! was edited by hand is kept and no longer tracked, so its tool runs twice: `render`, `upgrade` and `check` warn.

use crate::paths::WORKFLOWS_PREFIX;
use std::path::Path;

use crate::contract::Contract;
use crate::manifest::Manifest;

/// Each separate workflow, the Builtin it ran and the recipe file that holds it now.
const MOVED: [(&str, &str, &str); 8] = [
    ("zizmor", "zizmor", "analysis"),
    ("agnix", "agnix", "analysis"),
    ("aislop", "aislop", "analysis"),
    ("plumber", "plumber", "analysis"),
    ("agent-docs", "ctxharness", "analysis"),
    ("rust-ci", "rust-ci", "testing"),
    ("inline-scripts", "inline-scripts", "testing"),
    ("scaffold-check", "scaffold-check", "testing"),
];

/// The file names those separate workflows and merged files have since 0.12.0 (ADR-0084), by their old names.
const RENAMED: [(&str, &str); 10] = [
    ("zizmor", "scan-zizmor"),
    ("agnix", "scan-agnix"),
    ("aislop", "scan-aislop"),
    ("plumber", "scan-plumber"),
    ("agent-docs", "ci-agent-docs"),
    ("rust-ci", "ci-rust"),
    ("inline-scripts", "ci-inline-scripts"),
    ("scaffold-check", "ci-scaffold-check"),
    ("analysis", "scan-analysis"),
    ("testing", "ci-testing"),
];

fn workflow(name: &str) -> String {
    format!("{WORKFLOWS_PREFIX}{name}.yml")
}

fn renamed(name: &str) -> &str {
    RENAMED
        .iter()
        .find(|(old, _)| *old == name)
        .map_or(name, |(_, new)| new)
}

/// The file the merged workflow of a recipe, `analysis` or `testing`, is rendered to.
pub(crate) fn recipe_file(recipe: &str) -> String {
    format!("{}.yml", renamed(recipe))
}

/// Every separate file there is for a moved workflow: under its old name, and under its name since 0.12.0.
fn separate_files(name: &str) -> [String; 2] {
    [workflow(name), workflow(renamed(name))]
}

/// The merged file of `contract` that runs what `path` ran, and the Builtin; `None` when `path` is not a moved file or nothing
/// took it over.
#[must_use]
pub fn replacement(contract: &Contract, path: &str) -> Option<(&'static str, String)> {
    let (_, builtin, recipe) = MOVED
        .iter()
        .find(|(old, ..)| separate_files(old).iter().any(|file| file == path))?;
    let merged = workflow(renamed(recipe));
    contract
        .files
        .iter()
        .any(|f| f.path == merged && f.builtins.iter().any(|b| b == builtin))
        .then_some((*builtin, merged))
}

/// The moved files that are on disk, as `(path, builtin, merged file)`, leaving out the files `duplicateIgnore` names.
fn present(contract: &Contract, root: &Path) -> Vec<(String, &'static str, String)> {
    let ignored = contract.duplicate_ignore.as_deref().unwrap_or_default();
    MOVED
        .iter()
        .flat_map(|(old, ..)| separate_files(old))
        .filter(|path| !contract.files.iter().any(|f| f.path == *path))
        .filter(|path| !ignored.iter().any(|i| i == "*" || i == path))
        .filter(|path| root.join(path).is_file())
        .filter_map(|path| {
            let (builtin, merged) = replacement(contract, &path)?;
            Some((path, builtin, merged))
        })
        .collect()
}

/// One warning for each separate file that is still there beside the merged file that runs the same tool. `deleting` names the
/// files the render at hand deletes, which a dry run still finds on disk.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path, deleting: &[&str]) -> Vec<String> {
    present(contract, root)
        .into_iter()
        .filter(|(path, ..)| !deleting.contains(&path.as_str()))
        .map(|(path, builtin, merged)| {
            format!(
                "{path} is still there, and {merged} now runs {builtin}, so it runs twice. Move what you changed into a Preset, then `git rm {path}`, or add it to duplicateIgnore in the options of the scaffold config (docs/adopting.md#upgrading)"
            )
        })
        .collect()
}

/// The moved files that are on disk and that the manifest still records: the render that moves them has not run, so `check` fails.
#[must_use]
pub fn stale(contract: &Contract, root: &Path, manifest: &Manifest) -> Vec<String> {
    present(contract, root)
        .into_iter()
        .map(|(path, ..)| path)
        .filter(|path| manifest.files.contains_key(path))
        .collect()
}

/// Whether `check` fails on the moved files it found: always while one is still recorded as rendered, and under `--strict` for any.
#[must_use]
pub fn fails_check(strict: bool, stale: &[String], warned: &[String]) -> bool {
    !stale.is_empty() || (strict && !warned.is_empty())
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::contract::parse_contract;
    use crate::manifest::ManifestEntry;
    use crate::testutil::put;
    use serde_json::{Value, json};

    const ZIZMOR: &str = workflow_path!("scan-zizmor.yml");

    fn contract(extra: Value) -> Contract {
        let mut doc = json!({
            "schemaVersion": 4, "pins": [], "escapeHatch": {"uses": 0, "constructs": 0},
            "files": [{"path": workflow_path!("scan-analysis.yml"), "class": "owned", "mode": "0644", "content": "x", "builtins": ["zizmor"]}]
        });
        for (key, value) in extra.as_object().expect("an object") {
            doc[key] = value.clone();
        }
        parse_contract(&doc).expect("a valid contract")
    }

    #[test]
    fn a_moved_file_beside_the_merged_one_is_warned_about() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ZIZMOR, "x");
        let found = warnings(&contract(json!({})), dir.path(), &[]);
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with(&format!("{ZIZMOR} is still there, and .github/workflows/scan-analysis.yml now runs zizmor, so it runs twice.")), "{found:?}");
    }

    #[test]
    fn a_file_the_render_is_about_to_delete_is_not_warned_about() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ZIZMOR, "x");
        assert!(warnings(&contract(json!({})), dir.path(), &[ZIZMOR]).is_empty());
        assert_eq!(
            warnings(&contract(json!({})), dir.path(), &["other.yml"]).len(),
            1
        );
    }

    #[test]
    fn nothing_is_said_when_the_file_is_gone_ignored_or_still_rendered() {
        let dir = tempfile::tempdir().unwrap();
        assert!(warnings(&contract(json!({})), dir.path(), &[]).is_empty());
        put(dir.path(), ZIZMOR, "x");
        for ignore in [ZIZMOR, "*"] {
            assert!(
                warnings(
                    &contract(json!({"duplicateIgnore": [ignore]})),
                    dir.path(),
                    &[]
                )
                .is_empty()
            );
        }
        let rendered = contract(
            json!({"files": [{"path": ZIZMOR, "class": "owned", "mode": "0644", "content": "x", "builtins": ["zizmor"]}]}),
        );
        assert!(warnings(&rendered, dir.path(), &[]).is_empty());
    }

    #[test]
    fn a_file_whose_tool_the_merged_workflow_does_not_run_is_not_moved() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), workflow_path!("scan-agnix.yml"), "x");
        assert!(warnings(&contract(json!({})), dir.path(), &[]).is_empty());
        assert!(replacement(&contract(json!({})), workflow_path!("ci.yml")).is_none());
    }

    #[test]
    fn a_moved_file_is_stale_only_while_the_manifest_records_it() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ZIZMOR, "x");
        let mut manifest = Manifest::empty();
        assert!(stale(&contract(json!({})), dir.path(), &manifest).is_empty());
        manifest.files.insert(
            ZIZMOR.to_owned(),
            ManifestEntry {
                class: crate::contract::FileClass::Owned,
                hash: None,
                remove_on_detach: false,
                builtins: Vec::new(),
            },
        );
        assert_eq!(
            stale(&contract(json!({})), dir.path(), &manifest),
            vec![ZIZMOR]
        );
    }

    #[test]
    fn check_fails_on_a_stale_file_always_and_on_a_kept_one_under_strict() {
        let one = vec![ZIZMOR.to_owned()];
        assert!(!fails_check(false, &[], &[]));
        assert!(!fails_check(true, &[], &[]));
        assert!(!fails_check(false, &[], &one));
        assert!(fails_check(true, &[], &one));
        assert!(fails_check(false, &one, &one));
    }
}
