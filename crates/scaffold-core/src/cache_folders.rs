//! The warning that goes with the `no-cache-files` builtin: a cache or dependency folder that git already tracks fails that check on the
//! first pull request after the upgrade that brings it, so `render` (and `upgrade`, which ends in a render) and `doctor` name each one
//! first, with the fix (docs/workflow-layer.md#the-no-cache-files-builtin).
//!
//! The folder list is read from the rendered script, the `cache_dirs` line of `.github/scripts/check-no-cache-files.sh` in the contract,
//! so the warning, the `hk` step and the CI job read one list, and a Preset that changes it changes all three. A contract without that file
//! (the builtin left out, or a package that predates it) gives no list and no warning. The matching is the script's: whole folder names, at
//! any depth, the outermost match only.

use std::path::Path;

use crate::contract::Contract;

/// The script the builtin renders, where the folder list lives.
pub const SCRIPT: &str = ".github/scripts/check-no-cache-files.sh";

/// The folders on the script's `cache_dirs="..."` line, or `None` when the contract has no such script or the line is missing.
pub fn folders_of(contract: &Contract) -> Option<Vec<String>> {
    let script = contract.files.iter().find(|f| f.path == SCRIPT)?;
    let line = script
        .content
        .as_deref()?
        .lines()
        .find_map(|l| l.strip_prefix("cache_dirs=\""))?;
    Some(
        line.trim_end_matches('"')
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
    )
}

/// The cache folders `paths` sit under, each once and sorted. A folder matches when the end of a directory prefix of a path is the
/// folder, component for component, so `target` matches `target/` and `crates/a/target/` and not `target.md` or `my-target/`, and
/// `.pkl-gen/cache` matches only those two names in that order. The outermost match of a path is the one named.
pub fn tracked_under(paths: &[String], folders: &[String]) -> Vec<String> {
    let mut found: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            let (dir, _) = path.rsplit_once('/')?;
            let parts: Vec<&str> = dir.split('/').collect();
            (1..=parts.len()).find_map(|end| {
                let prefix = &parts[..end];
                folders.iter().find_map(|folder| {
                    let names: Vec<&str> = folder.split('/').collect();
                    prefix.ends_with(&names).then(|| prefix.join("/"))
                })
            })
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// One warning for a tracked cache folder: what it is, what fails, and the two commands that fix it.
pub fn warning(folder: &str) -> String {
    format!(
        "{folder}/ is tracked by git, and the no-cache-files check fails on it: a tool writes it, so it must not be committed. Fix: git rm -r --cached {folder} && echo '{folder}/' >> .gitignore, then commit (docs/adopting.md#upgrading)"
    )
}

/// Every file git tracks under `root`, or `None` when `root` is not a git work tree or git cannot run.
pub fn git_tracked(root: &Path) -> Option<Vec<String>> {
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(root).args(["ls-files", "-z"]);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    let output = command.output().ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect()
    })
}

/// The warnings for this contract and this repository: one per tracked cache folder. Empty when the contract renders no script, when
/// `root` is not a git work tree, and when nothing is tracked under a cache folder.
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    let Some(folders) = folders_of(contract) else {
        return Vec::new();
    };
    let Some(paths) = git_tracked(root) else {
        return Vec::new();
    };
    tracked_under(&paths, &folders)
        .iter()
        .map(|f| warning(f))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Mode;
    use crate::testutil::{contract_of, git, git_repo, owned, put};

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    fn script(list: &str) -> String {
        format!("#!/usr/bin/env bash\nset -uo pipefail\n\ncache_dirs=\"{list}\"\n\nroot=\"\"\n")
    }

    fn contract_with(list: &str) -> Contract {
        contract_of(vec![owned(SCRIPT, &script(list), Mode::Executable)])
    }

    #[test]
    fn the_folders_are_read_from_the_cache_dirs_line_of_the_script() {
        assert_eq!(
            folders_of(&contract_with("target .cache .pkl-gen/cache")),
            Some(strings(&["target", ".cache", ".pkl-gen/cache"]))
        );
    }

    #[test]
    fn a_contract_without_the_script_or_the_line_has_no_folders() {
        assert_eq!(folders_of(&contract_of(vec![])), None);
        let other = contract_of(vec![owned(SCRIPT, "#!/bin/sh\n", Mode::Executable)]);
        assert_eq!(folders_of(&other), None);
    }

    #[test]
    fn a_folder_matches_at_any_depth_once_and_sorted() {
        let paths = strings(&[
            "target/debug/a",
            "target/debug/b",
            "crates/x/target/c",
            "src/main.rs",
        ]);
        assert_eq!(
            tracked_under(&paths, &strings(&["target"])),
            strings(&["crates/x/target", "target"])
        );
    }

    #[test]
    fn only_whole_folder_names_match() {
        let paths = strings(&[
            "target.md",
            "docs/target.md",
            "my-target/x",
            "mutants.out.txt",
            "a.cache/b",
        ]);
        assert!(tracked_under(&paths, &strings(&["target", "mutants.out", ".cache"])).is_empty());
    }

    #[test]
    fn a_folder_of_two_names_matches_only_in_that_order() {
        let paths = strings(&[
            ".pkl-gen/cache/package/x.pkl",
            ".pkl-gen/manifest.json",
            "docs/cache/notes.md",
        ]);
        assert_eq!(
            tracked_under(&paths, &strings(&[".pkl-gen/cache"])),
            strings(&[".pkl-gen/cache"])
        );
    }

    #[test]
    fn the_outermost_match_is_named() {
        let paths = strings(&["node_modules/a/node_modules/b/index.js"]);
        assert_eq!(
            tracked_under(&paths, &strings(&["node_modules"])),
            strings(&["node_modules"])
        );
    }

    #[test]
    fn the_warning_names_the_folder_and_the_fix() {
        let text = warning("target");
        assert!(text.starts_with("target/ is tracked by git"), "{text}");
        assert!(text.contains("git rm -r --cached target"), "{text}");
        assert!(text.contains("echo 'target/' >> .gitignore"), "{text}");
    }

    #[test]
    fn a_repository_that_tracks_a_cache_folder_gets_one_warning_for_it() {
        let repo = git_repo(&[("src/lib.rs", "")]);
        put(&repo.root, "target/release/app", "x");
        put(&repo.root, ".cache/y", "x");
        git(&repo.root, &["add", "-f", "target/release/app"]);
        let found = warnings(&contract_with("target .cache"), &repo.root);
        assert_eq!(
            found,
            vec![warning("target")],
            "an untracked .cache is not named"
        );
    }

    #[test]
    fn no_script_or_no_git_means_no_warning() {
        let repo = git_repo(&[("target/x", "")]);
        assert!(warnings(&contract_of(vec![]), &repo.root).is_empty());
        let plain = tempfile::tempdir().unwrap();
        put(plain.path(), "target/x", "");
        assert!(warnings(&contract_with("target"), plain.path()).is_empty());
    }
}
