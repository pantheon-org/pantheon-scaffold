//! How a repository writes its commit subjects, read by `migrate` (#825). The package renders a title check that accepts only
//! conventional commit titles, and release-please, which releases only from them. In a repository that writes its subjects another
//! way the check fails every pull request and release-please proposes no release, so `migrate` warns before anything is written.
//! `check` does not read the history.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::backlog::BRANCH_TYPES;
use crate::contract::Contract;
use crate::guard::git;
use crate::release_history::{CONFIG, ROOT_CONFIG};
use crate::workflow_path;

/// The pull request title check the `conventional-commits` Builtin renders.
const TITLE_CHECK: &str = workflow_path!("pr-conventional-commits.yml");
/// The branch `origin` calls its default, where the clone knows it.
const ORIGIN_DEFAULT: &str = "refs/remotes/origin/HEAD";

/// A subject that starts with a commit type the package renders, an optional scope and an optional `!`.
static CONVENTIONAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:{})(?:\([^)]+\))?!?: \S",
        BRANCH_TYPES.join("|")
    ))
    .expect("the commit types make a valid pattern")
});

/// One warning when fewer than half of the last 50 commit subjects are conventional and the contract renders the title check or
/// release-please. Nothing when the repository has no commits.
#[must_use]
pub fn warnings(contract: &Contract, root: &Path) -> Vec<String> {
    let needs_types = contract
        .files
        .iter()
        .any(|f| [TITLE_CHECK, CONFIG, ROOT_CONFIG].contains(&f.path.as_str()));
    if !needs_types {
        return Vec::new();
    }
    let subjects = subjects(root);
    let total = subjects.len();
    let conventional = subjects.iter().filter(|s| CONVENTIONAL.is_match(s)).count();
    if conventional * 2 >= total {
        return Vec::new();
    }
    vec![format!(
        "{conventional} of the last {total} commit subjects start with a conventional commit type (`feat: ...`, `fix: ...`). The scaffold's title check fails a pull request title without one, and release-please proposes no release from such commits. Fix: write conventional pull request titles from the onboarding pull request on and squash-merge, so only the titles matter, or leave both out with `without {{ \"conventional-commits\"; \"commit-types\"; \"release-please\" }}` in the options of the scaffold config (docs/migrate.md#the-commit-subjects)"
    )]
}

/// The subjects of the last 50 commits on the default branch, without merge commits, whose subjects git or GitHub wrote. The
/// default branch is `origin`'s, or the one checked out when the clone does not know it. None without a commit.
fn subjects(root: &Path) -> Vec<String> {
    let known = git(root, &["rev-parse", "--verify", "--quiet", ORIGIN_DEFAULT]).is_some();
    let branch = if known { ORIGIN_DEFAULT } else { "HEAD" };
    git(
        root,
        &[
            "log",
            "--no-merges",
            "--max-count=50",
            "--format=%s",
            branch,
            "--",
        ],
    )
    .map(|log| log.lines().map(str::to_owned).collect())
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::parse_contract;
    use crate::testutil::{Repo, git as run_git, git_repo};
    use serde_json::json;

    fn contract(path: &str) -> Contract {
        parse_contract(&json!({
            "schemaVersion": 4, "pins": [],
            "files": [{"path": path, "class": "owned", "mode": "0644", "content": "x"}],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .expect("a valid contract")
    }

    fn commit(repo: &Repo, subject: &str) {
        run_git(
            &repo.root,
            &["commit", "-q", "--allow-empty", "-m", subject],
        );
    }

    /// A repository whose only commits have these subjects, oldest first.
    fn history(subjects: &[&str]) -> Repo {
        let repo = git_repo(&[("a", "a")]);
        let (first, rest) = subjects.split_first().expect("a subject");
        run_git(&repo.root, &["commit", "-q", "--amend", "-m", first]);
        for subject in rest {
            commit(&repo, subject);
        }
        repo
    }

    fn found(repo: &Repo) -> Vec<String> {
        warnings(&contract(TITLE_CHECK), &repo.root)
    }

    #[test]
    fn a_history_without_conventional_subjects_is_warned_about_with_the_count_and_the_fix() {
        let found = found(&history(&[
            "Posters: logos",
            "New pack (#1)",
            "fix: a typo",
        ]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("1 of the last 3 commit subjects start with"),
            "{found:?}"
        );
        assert!(
            found[0].contains("Fix: write conventional pull request titles"),
            "{found:?}"
        );
        assert!(
            found[0].contains(
                "`without { \"conventional-commits\"; \"commit-types\"; \"release-please\" }`"
            ),
            "{found:?}"
        );
    }

    #[test]
    fn half_conventional_is_enough() {
        assert!(found(&history(&["feat: one", "Two"])).is_empty());
    }

    #[test]
    fn a_scope_and_a_breaking_mark_are_conventional_and_a_near_miss_is_not() {
        for subject in ["feat: a", "fix(cli): a", "chore!: a", "build(deps)!: A"] {
            assert!(CONVENTIONAL.is_match(subject), "{subject}");
        }
        for subject in [
            "Feat: a",
            "feature: a",
            "feat a",
            "feat:a",
            "feat(): a",
            "a feat: b",
            "feat: ",
        ] {
            assert!(!CONVENTIONAL.is_match(subject), "{subject}");
        }
    }

    #[test]
    fn only_the_last_fifty_commits_count() {
        // All 51 are under half, the last 50 are exactly half.
        let mut subjects = vec!["Free text"; 26];
        subjects.extend(["feat: new"; 25]);
        assert!(found(&history(&subjects)).is_empty());
    }

    #[test]
    fn a_merge_commit_is_not_counted() {
        let repo = history(&["feat: one"]);
        run_git(&repo.root, &["switch", "-q", "-c", "side"]);
        commit(&repo, "fix: two");
        for _ in 0..3 {
            run_git(&repo.root, &["switch", "-q", "main"]);
            run_git(
                &repo.root,
                &["merge", "-q", "--no-ff", "-m", "Merge side", "side"],
            );
            run_git(&repo.root, &["switch", "-q", "side"]);
            commit(&repo, "fix: more");
        }
        run_git(&repo.root, &["switch", "-q", "main"]);
        assert!(found(&repo).is_empty());
    }

    #[test]
    fn the_default_branch_of_origin_is_read_rather_than_the_branch_checked_out() {
        let repo = history(&["Free text"]);
        run_git(
            &repo.root,
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        );
        run_git(
            &repo.root,
            &["symbolic-ref", ORIGIN_DEFAULT, "refs/remotes/origin/main"],
        );
        commit(&repo, "feat: on the branch");
        commit(&repo, "feat: on the branch too");
        assert!(found(&repo)[0].starts_with("0 of the last 1 "));
    }

    #[test]
    fn a_repository_with_no_commits_and_a_folder_without_git_say_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(warnings(&contract(TITLE_CHECK), dir.path()).is_empty());
        run_git(dir.path(), &["init", "-q", "-b", "main"]);
        assert!(warnings(&contract(TITLE_CHECK), dir.path()).is_empty());
    }

    #[test]
    fn release_please_alone_is_reason_enough_and_neither_is_none() {
        let repo = history(&["Free text"]);
        for path in [CONFIG, ROOT_CONFIG] {
            assert_eq!(warnings(&contract(path), &repo.root).len(), 1, "{path}");
        }
        assert!(warnings(&contract("a.toml"), &repo.root).is_empty());
    }
}
