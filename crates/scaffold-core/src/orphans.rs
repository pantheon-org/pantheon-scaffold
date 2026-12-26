//! The files a migration leaves behind (#536). When `migrate` replaces a file with the scaffold's version, the paths the old file
//! named (a script in a `run:` step, a local action in `uses: ./`, a hook or task command) may no longer be named by anything.
//! This module finds them: every file a replaced file referenced that nothing left after the write references, neither a
//! rendered file nor one of the repository's own. It reads the disk and writes nothing.
//!
//! A reference is a path as text: a word made of the characters of a path that names a file or folder under `.github/`. A folder
//! stands for every file under it. Only `.github/` is searched, because a replaced workflow also names the repository's own sources
//! (`--manifest-path crates/x/Cargo.toml`), which nothing else in `.github/` names and which are never left behind. A name counts
//! wherever it appears, comments included, so a file a comment still mentions is kept.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

/// Where an orphan can live: the folder the rendered workflows and their scripts occupy.
const SCOPE: &str = ".github/";

/// A file nothing references after the write, and the replaced file that referenced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orphan {
    pub path: String,
    pub used_by: String,
}

/// A file by its path and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub path: String,
    pub text: String,
}

impl Text {
    #[must_use]
    pub fn new(path: &str, text: &str) -> Self {
        Self {
            path: path.to_owned(),
            text: text.to_owned(),
        }
    }
}

/// The files `replaced` referenced, as they are on disk under `root`, that no file of `rendered` or `own` references any more. A
/// rendered path is never an orphan, and neither is a replaced one. An own file that is itself an orphan does not keep another
/// alive: two scripts that call each other, and nothing else calls, are both reported. Sorted by path.
#[must_use]
pub fn find(root: &Path, replaced: &[Text], rendered: &[Text], own: &[Text]) -> Vec<Orphan> {
    let excluded: BTreeSet<&str> = rendered
        .iter()
        .chain(replaced)
        .map(|t| t.path.as_str())
        .collect();
    let own_text: BTreeMap<&str, &str> = own
        .iter()
        .map(|t| (t.path.as_str(), t.text.as_str()))
        .collect();
    let candidates = reachable(root, replaced, &excluded, &own_text);
    let mut alive: Vec<&str> = rendered
        .iter()
        .chain(own)
        .filter(|t| !candidates.contains_key(&t.path))
        .map(|t| t.text.as_str())
        .collect();
    let mut open = candidates;
    loop {
        let (kept, rest): (BTreeMap<_, _>, BTreeMap<_, _>) =
            open.into_iter().partition(|(path, (name, _))| {
                alive
                    .iter()
                    .any(|text| names(text, path) || names(text, name))
            });
        open = rest;
        if kept.is_empty() {
            break;
        }
        alive.extend(
            kept.keys()
                .filter_map(|path| own_text.get(path.as_str()).copied()),
        );
    }
    open.into_iter()
        .map(|(path, (_, used_by))| Orphan { path, used_by })
        .collect()
}

/// Every file under `.github/` a replaced file names, and every one those name in turn through the repository's own files: by path,
/// the name it was found by and the replaced file it came from.
fn reachable(
    root: &Path,
    replaced: &[Text],
    excluded: &BTreeSet<&str>,
    own_text: &BTreeMap<&str, &str>,
) -> BTreeMap<String, (String, String)> {
    let mut found: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut queue: Vec<(String, String)> = replaced
        .iter()
        .map(|t| (t.text.clone(), t.path.clone()))
        .collect();
    while let Some((text, used_by)) = queue.pop() {
        for name in words(&text) {
            for path in files_named(root, &name) {
                if excluded.contains(path.as_str()) {
                    continue;
                }
                // Each file is visited once, so scripts that call each other end the walk.
                let Entry::Vacant(slot) = found.entry(path) else {
                    continue;
                };
                if let Some(next) = own_text.get(slot.key().as_str()) {
                    queue.push(((*next).to_owned(), used_by.clone()));
                }
                slot.insert((name.clone(), used_by.clone()));
            }
        }
    }
    found
}

/// The words of `text` that could be a path under `.github/`, without a leading `./` or a trailing full stop.
fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !is_path_char(c))
        .map(|word| word.trim_start_matches("./").trim_end_matches('.'))
        .filter(|word| word.starts_with(SCOPE) && !word.split('/').any(|part| part == ".."))
        .map(str::to_owned)
        .collect()
}

fn is_path_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')
}

/// The files `name` stands for: itself when it is a file, every file under it when it is a folder, none when it is neither.
/// Symbolic links are not followed.
fn files_named(root: &Path, name: &str) -> Vec<String> {
    let Ok(meta) = std::fs::symlink_metadata(root.join(name)) else {
        return Vec::new();
    };
    if meta.is_file() {
        return vec![name.to_owned()];
    }
    if !meta.is_dir() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(root.join(name)) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .filter_map(Result::ok)
        .flat_map(|entry| {
            files_named(
                root,
                &format!(
                    "{}/{}",
                    name.trim_end_matches('/'),
                    entry.file_name().to_string_lossy()
                ),
            )
        })
        .collect();
    out.sort();
    out
}

/// Whether `text` names `path` as a whole word: a longer path that contains it (`a.sh.bak`, `old/a.sh`) does not count.
fn names(text: &str, path: &str) -> bool {
    let pattern = format!(
        r"(?:^|[^A-Za-z0-9_./-])(?:\./)?{}(?:$|[^A-Za-z0-9_./-])",
        regex::escape(path)
    );
    Regex::new(&pattern).is_ok_and(|re| re.is_match(text))
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::testutil::put;

    const OLD_PLUMBER: &str = "jobs:\n  gate:\n    steps:\n      - run: bash .github/workflows/scripts/plumber-gate.sh\n      - run: ./.github/workflows/scripts/plumber-file-issues.sh \"$X\"\n      - run: |\n          set -e\n          .github/workflows/scripts/plumber-pr-comment.sh>out.txt\n";
    const NEW_PLUMBER: &str =
        "jobs:\n  gate:\n    steps:\n      - run: bash .github/scripts/plumber-gate.sh\n";

    fn scripts(root: &Path) {
        for name in ["plumber-gate", "plumber-file-issues", "plumber-pr-comment"] {
            put(
                root,
                &format!(".github/workflows/scripts/{name}.sh"),
                "echo\n",
            );
        }
    }

    fn paths(found: &[Orphan]) -> Vec<&str> {
        found.iter().map(|o| o.path.as_str()).collect()
    }

    #[test]
    fn every_script_the_replaced_workflow_ran_and_nothing_else_runs_is_an_orphan() {
        let dir = tempfile::tempdir().unwrap();
        scripts(dir.path());
        let found = find(
            dir.path(),
            &[Text::new(workflow_path!("scan-plumber.yml"), OLD_PLUMBER)],
            &[Text::new(workflow_path!("scan-plumber.yml"), NEW_PLUMBER)],
            &[
                Text::new(".github/workflows/scripts/plumber-gate.sh", "echo\n"),
                Text::new(".github/workflows/scripts/plumber-file-issues.sh", "echo\n"),
                Text::new(".github/workflows/scripts/plumber-pr-comment.sh", "echo\n"),
            ],
        );
        assert_eq!(
            paths(&found),
            vec![
                ".github/workflows/scripts/plumber-file-issues.sh",
                ".github/workflows/scripts/plumber-gate.sh",
                ".github/workflows/scripts/plumber-pr-comment.sh",
            ]
        );
        assert!(
            found
                .iter()
                .all(|o| o.used_by == workflow_path!("scan-plumber.yml"))
        );
    }

    #[test]
    fn a_script_a_kept_or_rendered_file_still_names_is_not_an_orphan() {
        let dir = tempfile::tempdir().unwrap();
        scripts(dir.path());
        let found = find(
            dir.path(),
            &[Text::new(workflow_path!("scan-plumber.yml"), OLD_PLUMBER)],
            &[Text::new(
                "mise.toml",
                "[tasks.gate]\nrun = \"bash .github/workflows/scripts/plumber-gate.sh\"\n",
            )],
            &[Text::new(
                workflow_path!("own.yml"),
                "jobs: {a: {steps: [{run: ./.github/workflows/scripts/plumber-file-issues.sh}]}}\n",
            )],
        );
        assert_eq!(
            paths(&found),
            vec![".github/workflows/scripts/plumber-pr-comment.sh"]
        );
    }

    #[test]
    fn scripts_that_only_call_each_other_are_both_orphans_and_a_live_one_keeps_what_it_calls() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/ci/a.sh", "bash .github/ci/b.sh\n");
        put(dir.path(), ".github/ci/b.sh", "bash .github/ci/a.sh\n");
        put(dir.path(), ".github/ci/c.sh", "bash .github/ci/d.sh\n");
        put(dir.path(), ".github/ci/d.sh", "echo\n");
        let own = [
            Text::new(".github/ci/a.sh", "bash .github/ci/b.sh\n"),
            Text::new(".github/ci/b.sh", "bash .github/ci/a.sh\n"),
            Text::new(".github/ci/c.sh", "bash .github/ci/d.sh\n"),
            Text::new(".github/ci/d.sh", "echo\n"),
            Text::new(workflow_path!("own.yml"), "run: bash .github/ci/c.sh\n"),
        ];
        let found = find(
            dir.path(),
            &[Text::new(
                workflow_path!("ci.yml"),
                "run: bash .github/ci/a.sh && bash .github/ci/c.sh\n",
            )],
            &[],
            &own,
        );
        assert_eq!(paths(&found), vec![".github/ci/a.sh", ".github/ci/b.sh"]);
    }

    #[test]
    fn a_local_action_folder_stands_for_every_file_under_it() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/actions/setup/action.yml", "runs: {}\n");
        put(dir.path(), ".github/actions/setup/run.sh", "echo\n");
        let found = find(
            dir.path(),
            &[Text::new(
                workflow_path!("ci.yml"),
                "steps:\n  - uses: ./.github/actions/setup\n",
            )],
            &[],
            &[],
        );
        assert_eq!(
            paths(&found),
            vec![
                ".github/actions/setup/action.yml",
                ".github/actions/setup/run.sh"
            ]
        );
    }

    #[test]
    fn a_name_outside_github_or_not_a_file_or_escaping_or_rendered_or_replaced_is_never_an_orphan()
    {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/x/rendered.sh", "echo\n");
        put(dir.path(), workflow_path!("old.yml"), "x\n");
        put(dir.path(), "crates/x/Cargo.toml", "[package]\n");
        let found = find(
            dir.path(),
            &[Text::new(
                workflow_path!("old.yml"),
                "run: cargo test --manifest-path crates/x/Cargo.toml && bash .github/x/missing.sh .github/../outside.sh /etc/passwd .github/x/rendered.sh .github/workflows/old.yml\n",
            )],
            &[Text::new(".github/x/rendered.sh", "echo\n")],
            &[],
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_file_that_still_names_the_folder_keeps_every_file_under_it() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/actions/setup/action.yml", "runs: {}\n");
        let found = find(
            dir.path(),
            &[Text::new(
                workflow_path!("ci.yml"),
                "steps:\n  - uses: ./.github/actions/setup\n",
            )],
            &[Text::new(
                workflow_path!("ci.yml"),
                "steps:\n  - uses: ./.github/actions/setup\n  - run: echo\n",
            )],
            &[],
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_longer_name_that_contains_the_path_does_not_keep_it_alive() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ".github/ci/run.sh", "echo\n");
        let found = find(
            dir.path(),
            &[Text::new(
                workflow_path!("a.yml"),
                "run: bash .github/ci/run.sh\n",
            )],
            &[Text::new(
                workflow_path!("a.yml"),
                "run: bash .github/ci/run.sh.bak && bash old/.github/ci/run.sh\n",
            )],
            &[],
        );
        assert_eq!(paths(&found), vec![".github/ci/run.sh"]);
    }
}
