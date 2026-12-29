//! The workflows of the repository's own, which keep the updater's GitHub Actions updates on under
//! `options.dependabotGithubActions = "auto"` (#979). The package cannot see the repository, so the runner lists the workflow files
//! and the package leaves out the ones it renders. When a render turns the updates on for that reason, the runner says so.

use std::path::Path;

use serde_json::Value;

use crate::contract::{Contract, FileClass};
use crate::duplicates::own_workflows;
use crate::equality::parse_yaml;
use crate::manifest::{find_manifest, read_manifest, sha256};
use crate::release_automerge::sets_option;
use crate::renovate_move::RENDERED as RENOVATE;

const DEPENDABOT: &str = ".github/dependabot.yml";
/// The description of the rule the renovate Builtin renders to turn the github-actions manager off.
const RENOVATE_OFF: &str = "options.dependabotGithubActions leaves the GitHub Actions updates out.";
/// The option, as written in the scaffold config.
pub const OPTION: &str = "dependabotGithubActions";

/// The workflow files under `root` that are the repository's own once it has rendered: every `.yml` and `.yaml` in
/// `.github/workflows/` except the ones the manifest records as owned and nobody has edited since, which the render writes again or
/// deletes. An edited one is kept when the package drops it, so it counts. With `force` the render deletes that one too, so no
/// owned file counts. A manifest that cannot be read counts nothing out; `render` and `check` report it themselves.
#[must_use]
pub fn workflow_files(root: &Path, force: bool) -> Vec<String> {
    let manifest = read_manifest(root).ok();
    own_workflows(root)
        .into_iter()
        .filter(|path| {
            manifest
                .as_ref()
                .and_then(|m| m.files.get(path))
                .filter(|entry| entry.class == FileClass::Owned)
                .is_none_or(|entry| !force && edited(&root.join(path), entry.hash.as_deref()))
        })
        .collect()
}

fn edited(path: &Path, rendered: Option<&str>) -> bool {
    rendered
        .is_some_and(|hash| std::fs::read_to_string(path).is_ok_and(|text| sha256(&text) != hash))
}

fn updates_actions(path: &str, text: &str) -> bool {
    if path == RENOVATE {
        return !text.contains(RENOVATE_OFF);
    }
    parse_yaml(text).is_ok_and(|doc| {
        doc.get("updates")
            .and_then(Value::as_array)
            .is_some_and(|updates| {
                updates
                    .iter()
                    .any(|u| u["package-ecosystem"] == "github-actions")
            })
    })
}

/// The notice for a repository, rendered before, whose updater leaves GitHub Actions alone and whose new render does not, because
/// of workflows of its own. `None` when the config text sets the option, so the owner has chosen.
#[must_use]
pub fn notice(contract: &Contract, root: &Path, config_text: &str) -> Option<String> {
    if sets_option(config_text, OPTION) || !matches!(find_manifest(root), Ok(Some(_))) {
        return None;
    }
    let updater = contract.files.iter().find(|f| {
        (f.path == RENOVATE || f.path == DEPENDABOT)
            && f.content
                .as_deref()
                .is_some_and(|text| updates_actions(&f.path, text))
    })?;
    let on_disk = |path: &str| std::fs::read_to_string(root.join(path)).ok();
    let was_on = on_disk(&updater.path).is_some_and(|text| updates_actions(&updater.path, &text));
    let own: Vec<String> = workflow_files(root, false)
        .into_iter()
        .filter(|path| !contract.files.iter().any(|f| &f.path == path))
        .collect();
    (!was_on && !own.is_empty()).then(|| {
        format!(
            "{} now updates GitHub Actions, because the repository has workflows of its own: {}. The workflows the scaffold renders stay left out. Set `{OPTION} = \"off\"` in options to keep the updates off, or `\"on\"` to accept them without this notice.",
            updater.path,
            own.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{MANIFEST_PATH, Manifest, ManifestEntry, serialise_manifest};

    const RENOVATE_ON: &str = "{ \"packageRules\": [] }\n";
    const DEPENDABOT_ON: &str = "version: 2\nupdates:\n  - package-ecosystem: github-actions\n";
    const DEPENDABOT_OFF: &str = "version: 2\nupdates:\n  - package-ecosystem: cargo\n";

    fn renovate_off() -> String {
        format!("{{ \"packageRules\": [{{ \"description\": \"{RENOVATE_OFF}\" }}] }}\n")
    }

    fn put(root: &Path, path: &str, text: &str) {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    /// A manifest that records these files as owned, with the hash of what each holds now.
    fn manifest(root: &Path, owned: &[&str]) {
        let mut m = Manifest::empty();
        for path in owned {
            let entry = ManifestEntry {
                class: FileClass::Owned,
                hash: std::fs::read_to_string(root.join(path))
                    .ok()
                    .map(|text| sha256(&text)),
                remove_on_detach: false,
                builtins: Vec::new(),
            };
            m.files.insert((*path).to_owned(), entry);
        }
        put(root, MANIFEST_PATH, &serialise_manifest(&m));
    }

    fn contract(files: &[(&str, &str)]) -> Contract {
        let files: Vec<Value> = files
            .iter()
            .map(|(path, content)| {
                serde_json::json!({ "path": path, "class": "owned", "mode": "0644", "content": content })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "schemaVersion": 4,
            "files": files,
            "pins": [],
            "escapeHatch": { "uses": 0, "constructs": 0 },
        }))
        .expect("a contract")
    }

    #[test]
    fn owned_workflows_are_not_the_repositorys_own() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["ci.yml", "mine.yaml", "note.md"] {
            put(
                dir.path(),
                &format!(".github/workflows/{name}"),
                "on: push\n",
            );
        }
        manifest(dir.path(), &[".github/workflows/ci.yml"]);
        assert_eq!(
            workflow_files(dir.path(), false),
            [".github/workflows/mine.yaml"]
        );
        put(dir.path(), ".github/workflows/ci.yml", "edited\n");
        assert_eq!(
            workflow_files(dir.path(), false),
            [".github/workflows/ci.yml", ".github/workflows/mine.yaml"]
        );
        assert_eq!(
            workflow_files(dir.path(), true),
            [".github/workflows/mine.yaml"]
        );
    }

    #[test]
    fn the_render_that_turns_updates_on_names_the_workflows_once() {
        for (path, off, on) in [
            (RENOVATE, renovate_off(), RENOVATE_ON),
            (DEPENDABOT, DEPENDABOT_OFF.to_owned(), DEPENDABOT_ON),
        ] {
            let dir = tempfile::tempdir().unwrap();
            put(dir.path(), ".github/workflows/mine.yml", "on: push\n");
            put(dir.path(), path, &off);
            manifest(dir.path(), &[path]);
            let new = contract(&[(path, on)]);
            let said = notice(&new, dir.path(), "options {}\n").expect("a notice");
            assert!(
                said.contains(path) && said.contains(".github/workflows/mine.yml"),
                "{said}"
            );
            let chosen = "options {\n  dependabotGithubActions = \"on\"\n}\n";
            assert_eq!(notice(&new, dir.path(), chosen), None);
            put(dir.path(), path, on);
            assert_eq!(notice(&new, dir.path(), "options {}\n"), None);
        }
    }

    #[test]
    fn there_is_no_notice_without_a_workflow_of_its_own_or_before_the_first_render() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), RENOVATE, &renovate_off());
        let new = contract(&[(RENOVATE, RENOVATE_ON)]);
        assert_eq!(notice(&new, dir.path(), ""), None);
        put(dir.path(), ".github/workflows/mine.yml", "on: push\n");
        assert_eq!(notice(&new, dir.path(), ""), None, "no manifest yet");
        manifest(dir.path(), &[RENOVATE]);
        let still_off = contract(&[(RENOVATE, &renovate_off())]);
        assert_eq!(notice(&still_off, dir.path(), ""), None, "stays off");
        assert!(notice(&new, dir.path(), "").is_some());
    }
}
