//! A kept `hk.pkl` that leaves `hk.shared.pkl` unused (#570). The hk Builtin renders `hk.shared.pkl`, which holds the hook steps every
//! repository shares, and seeds an `hk.pkl` that imports it. A repository that already had its own `hk.pkl` keeps it, because a seed
//! is never written over a file, and that `hk.pkl` usually writes its steps out instead of importing the shared ones. The shared steps
//! then never run, and nothing says so. `migrate`, `check`, `render` and `doctor` warn.

use std::path::Path;

use crate::contract::Contract;

/// The shared steps the hk Builtin renders and owns.
pub const SHARED: &str = "hk.shared.pkl";
/// Where a consumer gets it (ADR-0074). The package's own repository keeps it at the root.
pub const MOVED: &str = ".scaffold/hk.shared.pkl";
/// The hooks file it seeds, which a repository may already have.
pub const HOOKS: &str = "hk.pkl";

/// One warning when the contract renders `hk.shared.pkl` and the repository's `hk.pkl` does not import it. Nothing when the
/// repository has no `hk.pkl` (the seed will import it) or the hk Builtin is left out.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    let Some(shared) = [MOVED, SHARED]
        .into_iter()
        .find(|shared| contract.files.iter().any(|f| f.path == *shared))
    else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(root.join(HOOKS)) else {
        return Vec::new();
    };
    let quoted = format!("\"{shared}\"");
    let imports = text.lines().any(|line| {
        line.trim_start()
            .strip_prefix("import")
            .is_some_and(|rest| rest.trim_start().starts_with(&quoted))
    });
    if imports {
        return Vec::new();
    }
    vec![format!(
        "{HOOKS} is the repository's own and does not import {shared}, so the scaffold's hook steps in {shared} never run. Fix: adopt them with the one-off steps in docs/adopting.md#one-off-hkpkl, which keep your own steps, or leave the hk Builtin out with `without {{ \"hk\" }}` in the options of the scaffold config"
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::parse_contract;
    use crate::testutil::put;
    use serde_json::json;

    fn contract(paths: &[&str]) -> Contract {
        let files: Vec<_> = paths
            .iter()
            .map(|p| json!({"path": p, "class": if *p == HOOKS { "seed" } else { "owned" }, "mode": "0644", "content": "x"}))
            .collect();
        parse_contract(&json!({
            "schemaVersion": 4, "files": files, "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .expect("a valid contract")
    }

    const INLINE: &str = "amends \"package://x/hk@1#/Config.pkl\"\nlocal preCommit = new Mapping { [\"fmt\"] { check = \"cargo fmt --check\" } }\nhooks { [\"pre-commit\"] { steps = preCommit } }\n";

    #[test]
    fn an_own_hk_pkl_that_writes_its_steps_out_leaves_the_shared_steps_unused() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), HOOKS, INLINE);
        let found = warnings(&contract(&[SHARED, HOOKS]), dir.path());
        assert_eq!(found.len(), 1, "{found:?}");
        let text = &found[0];
        for part in [
            "hk.pkl is the repository's own and does not import hk.shared.pkl, so the scaffold's hook steps in hk.shared.pkl never run",
            "docs/adopting.md#one-off-hkpkl",
            "`without { \"hk\" }`",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
    }

    #[test]
    fn an_hk_pkl_that_imports_the_shared_steps_is_fine_and_a_commented_import_is_not() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            HOOKS,
            "amends \"package://x/hk@1#/Config.pkl\"\nimport \"hk.shared.pkl\" as shared\n",
        );
        assert!(warnings(&contract(&[SHARED, HOOKS]), dir.path()).is_empty());
        put(
            dir.path(),
            HOOKS,
            "amends \"package://x/hk@1#/Config.pkl\"\n// import \"hk.shared.pkl\" as shared\n",
        );
        assert_eq!(warnings(&contract(&[SHARED, HOOKS]), dir.path()).len(), 1);
    }

    #[test]
    fn no_hk_pkl_or_no_shared_steps_rendered_is_no_warning() {
        let dir = tempfile::tempdir().unwrap();
        assert!(warnings(&contract(&[SHARED, HOOKS]), dir.path()).is_empty());
        put(dir.path(), HOOKS, INLINE);
        assert!(warnings(&contract(&[HOOKS]), dir.path()).is_empty());
    }

    #[test]
    fn the_moved_shared_module_is_the_one_a_consumer_must_import() {
        let dir = tempfile::tempdir().unwrap();
        let contract = contract(&[MOVED, HOOKS]);
        put(dir.path(), HOOKS, "import \"hk.shared.pkl\" as shared\n");
        assert!(
            warnings(&contract, dir.path())[0].contains("does not import .scaffold/hk.shared.pkl")
        );
        put(
            dir.path(),
            HOOKS,
            "  import  \".scaffold/hk.shared.pkl\" as shared\n",
        );
        assert!(warnings(&contract, dir.path()).is_empty());
    }
}
