//! The warning that goes with the `file-size` builtin (#343): a ratchet over nothing reads as coverage, so `doctor` names the limits
//! that cover no file (docs/workflow-layer.md#the-file-size-builtin).
//!
//! The limits are read as `check-file-sizes.sh` reads them and matched by git itself, as the script matches them. Only two things are
//! reported: a policy that covers no tracked file at all, and a line that names a folder (its glob does not start with `**/`) and
//! matches nothing. A `**/*.<ext>` line for a language the repository does not use is normal, because the seeded policy lists many.

use std::path::Path;

use crate::contract::Contract;

/// The script the builtin renders: its presence in the contract is what says the repository opted in.
pub const SCRIPT: &str = ".github/scripts/check-file-sizes.sh";

/// The limits, seeded once and then the repository's.
pub const POLICY: &str = ".github/file-size-limits.conf";

/// The globs of the `<lines> <glob>` lines of `policy`.
fn limit_globs(policy: &str) -> Vec<&str> {
    policy
        .lines()
        .filter_map(|line| line.trim().split_once(char::is_whitespace))
        .filter(|(limit, _)| limit.parse::<u64>().is_ok_and(|n| n > 0))
        .map(|(_, glob)| glob.trim())
        .collect()
}

/// Whether a file git tracks under `root` matches `glob`, or `None` when git cannot say.
fn matches_a_file(root: &Path, glob: &str) -> Option<bool> {
    let mut command = std::process::Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--"])
        .arg(format!(":(glob){glob}"));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    let output = command.output().ok()?;
    output.status.success().then_some(!output.stdout.is_empty())
}

/// The warnings for this contract and this repository. Empty when the builtin is off, when the policy is not written yet (the next
/// `render` seeds it) and when `root` is not a git work tree.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    if !contract.files.iter().any(|f| f.path == SCRIPT) {
        return Vec::new();
    }
    let Ok(policy) = std::fs::read_to_string(root.join(POLICY)) else {
        return Vec::new();
    };
    let found: Vec<(&str, bool)> = limit_globs(&policy)
        .into_iter()
        .filter_map(|glob| matches_a_file(root, glob).map(|hit| (glob, hit)))
        .collect();
    if !found.iter().any(|(_, hit)| *hit) && matches_a_file(root, "**").is_some() {
        return vec![format!(
            "{POLICY} covers no tracked file, so the File Size check cannot fail. Fix: add a \"<lines> <glob>\" line that matches your source files (docs/workflow-layer.md#the-file-size-builtin)"
        )];
    }
    found
        .iter()
        .filter(|(glob, hit)| !hit && !glob.starts_with("**/"))
        .map(|(glob, _)| {
            format!(
                "{POLICY}: \"{glob}\" matches no tracked file, so its limit covers nothing. Fix: correct the path or delete the line"
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Mode;
    use crate::testutil::{contract_of, git_repo, owned, put};

    fn on() -> Contract {
        contract_of(vec![owned(SCRIPT, "#!/bin/sh\n", Mode::Executable)])
    }

    fn repo_with(policy: &str) -> crate::testutil::Repo {
        let repo = git_repo(&[("src/lib.rs", "")]);
        put(&repo.root, POLICY, policy);
        repo
    }

    #[test]
    fn only_limit_lines_give_a_glob() {
        let policy =
            "# 1 no\n\n  1000   **/*.rs  \nexclude vendor/**\n0 zero/**\nten x/**\n5 a b/**\r\n";
        assert_eq!(limit_globs(policy), vec!["**/*.rs", "a b/**"]);
    }

    #[test]
    fn a_policy_that_covers_a_file_is_quiet_about_languages_the_repository_does_not_use() {
        let repo = repo_with("10 **/*.rs\n10 **/*.py\n10 src/**\n");
        assert!(warnings(&on(), &repo.root).is_empty());
    }

    #[test]
    fn a_folder_line_that_matches_nothing_is_named() {
        let repo = repo_with("10 **/*.rs\n10 crates/gone/**\n");
        let found = warnings(&on(), &repo.root);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("\"crates/gone/**\""), "{found:?}");
    }

    #[test]
    fn a_policy_that_covers_nothing_gets_one_warning() {
        for policy in ["10 **/*.py\n10 gone/**\n", "# no limit\n"] {
            let repo = repo_with(policy);
            let found = warnings(&on(), &repo.root);
            assert_eq!(found.len(), 1, "{policy}: {found:?}");
            assert!(found[0].contains("covers no tracked file"), "{found:?}");
        }
    }

    #[test]
    fn nothing_is_said_when_the_builtin_is_off_the_policy_is_missing_or_there_is_no_git() {
        let repo = repo_with("10 gone/**\n");
        assert!(warnings(&contract_of(vec![]), &repo.root).is_empty());
        let unseeded = git_repo(&[("src/lib.rs", "")]);
        assert!(warnings(&on(), &unseeded.root).is_empty());
        let plain = tempfile::tempdir().unwrap();
        put(plain.path(), POLICY, "10 gone/**\n");
        assert!(warnings(&on(), plain.path()).is_empty());
    }
}
