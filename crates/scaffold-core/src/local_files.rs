//! The workflows, scripts and actions of the repository's own, and the reason the scaffold config gives for each (`options.localFiles`,
//! ADR-0099). `check` compares the list with the files git tracks: a file the package does not render and the list does not name fails it, and
//! so does an entry that no longer covers a file. A repository that does not set the option is not checked. Nothing is changed.

use std::collections::BTreeSet;
use std::path::Path;

use crate::cache_folders::git_tracked;
use crate::contract::Contract;
use crate::paths::WORKFLOWS_PREFIX;

/// Where composite actions live. One entry can name an action by its folder.
const ACTIONS_PREFIX: &str = ".github/actions/";
/// The folders whose files need a reason.
const PREFIXES: [&str; 3] = [WORKFLOWS_PREFIX, ".github/scripts/", ACTIONS_PREFIX];

/// What to do about an undeclared file, after the lines that name each one.
const ADVICE: &str = "before adding a file of its own, a repository checks whether the scaffold offers it: \
https://github.com/pantheon-org/pantheon-scaffold/blob/main/docs/adopting.md#local-files. If it does, switch that on and remove the file. \
If it does not and other repositories would want it, propose it: https://github.com/pantheon-org/pantheon-scaffold/issues/new/choose. \
To keep the file, add it to localFiles in the options of the scaffold config with the reason, or the link to the proposal";

/// The errors `check` stops on, one line each, or none when `options.localFiles` is not set or the list and the files agree.
#[must_use]
pub fn problems(contract: &Contract, root: &Path) -> Vec<String> {
    if contract.local_files.is_none() {
        return Vec::new();
    }
    match git_tracked(root) {
        Some(tracked) => compare(contract, &tracked),
        None => vec![
            "localFiles is set and git cannot list the tracked files, so the repository's own files were not checked"
                .to_owned(),
        ],
    }
}

fn compare(contract: &Contract, tracked: &[String]) -> Vec<String> {
    let rendered: BTreeSet<&str> = contract.files.iter().map(|f| f.path.as_str()).collect();
    let own: Vec<&str> = tracked
        .iter()
        .map(String::as_str)
        .filter(|path| needs_reason(path) && !rendered.contains(path))
        .collect();
    let declared: Vec<&str> = contract
        .local_files
        .iter()
        .flatten()
        .map(|file| file.path.as_str())
        .collect();
    let undeclared: Vec<String> = own
        .iter()
        .filter(|path| !declared.iter().any(|entry| covers(entry, path)))
        .map(|path| {
            format!("{path} is not rendered by the scaffold, and localFiles gives no reason for it")
        })
        .collect();
    let advice = (!undeclared.is_empty()).then(|| ADVICE.to_owned());
    let stale = declared
        .iter()
        .filter(|entry| !own.iter().any(|path| covers(entry, path)))
        .map(|entry| stale_entry(entry, rendered.contains(entry)));
    undeclared.into_iter().chain(advice).chain(stale).collect()
}

/// Whether a tracked file is one the repository has to give a reason for. Markdown beside the files runs nothing.
fn needs_reason(path: &str) -> bool {
    PREFIXES.iter().any(|prefix| path.starts_with(prefix)) && !path.ends_with(".md")
}

/// Whether the entry names the file, or the folder of the one action the file belongs to.
fn covers(entry: &str, path: &str) -> bool {
    entry == path || (is_action_folder(entry) && path.starts_with(entry))
}

/// `.github/actions/<name>/`, and nothing wider or deeper: a folder of workflows or scripts is declared file by file.
fn is_action_folder(entry: &str) -> bool {
    entry
        .strip_prefix(ACTIONS_PREFIX)
        .and_then(|rest| rest.strip_suffix('/'))
        .is_some_and(|name| !name.is_empty() && !name.contains('/'))
}

fn stale_entry(entry: &str, rendered: bool) -> String {
    let why = if rendered {
        "the scaffold renders that file now"
    } else {
        "no tracked file of the repository's own matches it (name one file under .github/workflows/, .github/scripts/ or .github/actions/, or one action as .github/actions/<name>/)"
    };
    format!("localFiles names {entry}, but {why}: remove or correct the entry")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{LocalFile, Mode};
    use crate::testutil::{contract_of, git, git_repo, owned, put};

    const RENDERED: &str = ".github/workflows/scan.yml";
    const OWN: &str = ".github/scripts/own.sh";
    const ACTION: &str = ".github/actions/setup/";

    fn contract(declared: Option<&[&str]>) -> Contract {
        let mut contract = contract_of(vec![owned(RENDERED, "x", Mode::Regular)]);
        contract.local_files = declared.map(|paths| {
            paths
                .iter()
                .map(|path| LocalFile {
                    path: (*path).to_owned(),
                    reason: "only this repository needs it".to_owned(),
                })
                .collect()
        });
        contract
    }

    fn found(declared: &[&str], tracked: &[&str]) -> Vec<String> {
        let tracked: Vec<String> = tracked.iter().map(|p| (*p).to_owned()).collect();
        compare(&contract(Some(declared)), &tracked)
    }

    #[test]
    fn an_undeclared_file_is_named_with_one_line_of_advice() {
        let lines = found(&[], &[RENDERED, OWN, ".github/workflows/own.yml"]);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].starts_with(OWN), "{lines:?}");
        assert!(
            lines[1].starts_with(".github/workflows/own.yml"),
            "{lines:?}"
        );
        assert_eq!(lines[2], ADVICE);
    }

    #[test]
    fn a_declared_file_and_a_rendered_one_pass() {
        assert!(found(&[OWN], &[RENDERED, OWN]).is_empty());
    }

    #[test]
    fn markdown_and_files_in_other_folders_need_no_reason() {
        let tracked = [
            ".github/scripts/README.md",
            "scripts/own.sh",
            ".github/labels.txt",
        ];
        assert!(found(&[], &tracked).is_empty());
    }

    #[test]
    fn an_action_is_declared_by_its_folder() {
        let tracked = [
            ".github/actions/setup/action.yml",
            ".github/actions/setup/run.sh",
        ];
        assert!(found(&[ACTION], &tracked).is_empty());
        let other = found(
            &[ACTION],
            &[tracked[0], ".github/actions/setup-more/action.yml"],
        );
        assert_eq!(other.len(), 2, "{other:?}");
        assert!(other[0].starts_with(".github/actions/setup-more/action.yml"));
    }

    #[test]
    fn a_wider_folder_covers_nothing() {
        for entry in [
            ".github/scripts/",
            ".github/actions/",
            ".github/actions//",
            ".github/actions/setup/deep/",
        ] {
            let lines = found(&[entry], &[OWN, ".github/actions/setup/deep/a.sh"]);
            assert_eq!(lines.len(), 4, "{entry}: {lines:?}");
            assert!(lines[3].contains(&format!("localFiles names {entry}, but no tracked file")));
        }
    }

    #[test]
    fn an_entry_the_scaffold_renders_now_is_stale() {
        let lines = found(&[RENDERED], &[RENDERED]);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("the scaffold renders that file now"),
            "{lines:?}"
        );
    }

    #[test]
    fn the_tracked_files_are_read_from_git_and_only_when_the_option_is_set() {
        let repo = git_repo(&[("a.txt", "x")]);
        put(&repo.root, OWN, "x");
        assert!(problems(&contract(Some(&[])), &repo.root).is_empty());
        git(&repo.root, &["add", "."]);
        assert_eq!(problems(&contract(Some(&[])), &repo.root).len(), 2);
        assert!(problems(&contract(None), &repo.root).is_empty());
    }

    #[test]
    fn a_folder_git_cannot_read_fails_instead_of_passing() {
        let dir = tempfile::tempdir().unwrap();
        let lines = problems(&contract(Some(&[])), dir.path());
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("were not checked"), "{lines:?}");
    }
}
