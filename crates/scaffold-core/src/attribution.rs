//! The Builtin behind each rendered file, as the manifest records it (#586).
//!
//! The package names the Builtin(s) that render each file in the contract, and `render` copies the names into
//! `.pkl-gen/manifest.json`. A manifest written before the package did that lacks them, so the adoption report cannot say which Builtins
//! render a file. `check` and `doctor` warn then, naming the command that fills them in; under `--strict` `check` fails. Nothing here
//! changes a file: the fix is a `render`, which rewrites only the manifest.

use crate::contract::{Contract, FileClass};
use crate::manifest::Manifest;

/// The files whose manifest entry does not record the Builtins the contract names for them, in path order. A file the manifest does not
/// list is left out (the next render writes it with its Builtins), and so is an external file, which the runner never writes.
pub fn unrecorded(contract: &Contract, manifest: &Manifest) -> Vec<String> {
    let mut paths: Vec<String> = contract
        .files
        .iter()
        .filter(|f| f.class != FileClass::External && !f.builtins.is_empty())
        .filter(|f| {
            manifest
                .files
                .get(&f.path)
                .is_some_and(|entry| entry.builtins != f.builtins)
        })
        .map(|f| f.path.clone())
        .collect();
    paths.sort();
    paths
}

/// The warning for `paths`, or none when every file records its Builtins.
pub fn warning(paths: &[String]) -> Option<String> {
    let first = paths.first()?;
    Some(format!(
        "the manifest does not record which Builtin renders {} file(s), {first} among them. Fix: run `pantheon-scaffold render` (it rewrites only the manifest; no file changes). Until then the adoption report leaves out builtins_rendered (docs/adoption.md)",
        paths.len()
    ))
}

/// Whether `check --strict` fails on `unrecorded`: only under `--strict`, and only when a file lacks its Builtins.
pub fn fails_strict(strict: bool, unrecorded: &[String]) -> bool {
    strict && !unrecorded.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::parse_contract;
    use crate::manifest::ManifestEntry;
    use serde_json::json;

    fn contract(files: serde_json::Value) -> Contract {
        parse_contract(&json!({
            "schemaVersion": 4, "files": files, "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .expect("a valid contract")
    }

    fn entry(builtins: &[&str]) -> ManifestEntry {
        ManifestEntry {
            class: FileClass::Owned,
            hash: Some("h".into()),
            remove_on_detach: false,
            builtins: builtins.iter().map(|b| (*b).to_owned()).collect(),
        }
    }

    fn manifest(entries: &[(&str, ManifestEntry)]) -> Manifest {
        let mut manifest = Manifest::empty();
        for (path, entry) in entries {
            manifest.files.insert((*path).to_owned(), entry.clone());
        }
        manifest
    }

    fn file(path: &str, class: &str, builtins: &[&str]) -> serde_json::Value {
        let mut value = json!({"path": path, "class": class, "mode": "0644", "builtins": builtins});
        if class != "external" {
            value["content"] = json!("x");
        }
        value
    }

    #[test]
    fn a_manifest_that_records_the_builtins_has_nothing_unrecorded() {
        let c = contract(json!([file("a", "owned", &["hk"])]));
        assert!(unrecorded(&c, &manifest(&[("a", entry(&["hk"]))])).is_empty());
        assert_eq!(warning(&[]), None);
    }

    #[test]
    fn an_old_manifest_entry_is_unrecorded_and_the_warning_names_the_fix() {
        let c = contract(json!([
            file("b", "owned", &["rust-ci", "hk"]),
            file("a", "seed", &["hk"])
        ]));
        let m = manifest(&[("a", entry(&[])), ("b", entry(&["hk"]))]);
        let paths = unrecorded(&c, &m);
        assert_eq!(paths, ["a", "b"]);
        let text = warning(&paths).unwrap();
        assert!(text.contains("2 file(s)") && text.contains("a among them"));
        assert!(text.contains("pantheon-scaffold render"), "{text}");
    }

    #[test]
    fn only_strict_fails_and_only_with_something_unrecorded() {
        let some = ["a".to_owned()];
        assert!(fails_strict(true, &some));
        assert!(!fails_strict(false, &some));
        assert!(!fails_strict(true, &[]));
        assert!(!fails_strict(false, &[]));
    }

    #[test]
    fn a_file_the_manifest_lacks_an_external_file_and_a_file_with_no_builtin_are_left_out() {
        let c = contract(json!([
            file("new", "owned", &["hk"]),
            file("lock", "external", &["mise"]),
            file("mine", "owned", &[])
        ]));
        assert!(
            unrecorded(&c, &manifest(&[("lock", entry(&[])), ("mine", entry(&[]))])).is_empty()
        );
    }
}
