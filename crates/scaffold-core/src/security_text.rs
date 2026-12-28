//! The `SECURITY.md` the scaffold seeded with the wrong text (#997,
//! [ADR-0094](../../../docs/adr/0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md)). Up to 0.12 every Rust
//! repository without a binary was given the text of `pantheon-agentic-harness-dev-kit`, which names that repository's two crates.
//! `render` replaces a copy nobody edited, and `check` and `render` warn about any other copy that still names them. A repository that
//! has the crates is left alone: the text is right there.

use std::path::Path;

use crate::contract::{Contract, ContractFile, FileClass};
use crate::guard::git;
use crate::manifest::sha256;
use crate::paths::resolve_inside;
use crate::render::final_content;

const PATH: &str = "SECURITY.md";

/// The sha256 of the text that was seeded. The package only ever held one version of it.
const OLD_SHA256: &str = "3cb548c5f656fd6024014b61efab8d18b5cc9265d2d4d01cadf1ccb9fa710352";

/// The crates of `pantheon-agentic-harness-dev-kit` the old text names.
const CRATES: [&str; 2] = ["pahdk-core", "pahdk-install"];

/// Whether `text` is the old text, byte for byte.
fn is_old(text: &str) -> bool {
    sha256(text) == OLD_SHA256
}

/// Whether the repository has neither the crate's folder nor a tracked file in it, which a sparse checkout leaves off the disk.
fn is_absent(root: &Path, name: &str) -> bool {
    let folder = format!("crates/{name}");
    !root.join(&folder).is_dir()
        && git(root, &["ls-files", "--", &folder]).is_none_or(|tracked| tracked.is_empty())
}

/// Whether a render replaces the seed `f`, now `current` on disk, with `content`: it is the old text unedited, the repository has none
/// of the crates it names, and the package no longer renders it.
pub fn replaces(f: &ContractFile, current: &str, content: &str, root: &Path) -> bool {
    f.path == PATH
        && f.class == FileClass::Seed
        && is_old(current)
        && !is_old(content)
        && CRATES.iter().all(|name| is_absent(root, name))
}

/// Whether a render that stopped before it wrote the manifest already replaced the seed: `recorded` is still the old text's hash.
pub fn was_replaced(
    f: &ContractFile,
    current: &str,
    content: &str,
    recorded: Option<&str>,
) -> bool {
    f.path == PATH && recorded == Some(OLD_SHA256) && current == content && !is_old(content)
}

/// Whether `line` starts a paragraph or a list item of its own.
fn starts_block(line: &str) -> bool {
    let line = line.trim_start();
    line.is_empty() || line.starts_with("- ") || line.starts_with("* ")
}

/// The lines, numbered from 1, of every paragraph and list item that speaks of `crates/`. A word that holds a URL is left out: a link to
/// a crate elsewhere does not place it in this repository.
fn lines_about_crates(text: &str) -> Vec<(usize, String)> {
    let mut blocks: Vec<Vec<(usize, String)>> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let words: Vec<&str> = line
            .split_whitespace()
            .filter(|word| !word.contains("://"))
            .collect();
        let line = (index.saturating_add(1), words.join(" "));
        match blocks.last_mut() {
            Some(block) if !starts_block(&line.1) => block.push(line),
            _ => blocks.push(vec![line]),
        }
    }
    blocks
        .into_iter()
        .filter(|block| block.iter().any(|(_, line)| line.contains("crates/")))
        .flatten()
        .collect()
}

/// What to do about a seed at `current` that places another repository's crates in this one, or `None` when it does not.
pub fn warning(f: &ContractFile, current: &str, content: &str, root: &Path) -> Option<String> {
    if f.path != PATH || f.class != FileClass::Seed {
        return None;
    }
    let lines = lines_about_crates(current);
    let named: Vec<&str> = CRATES
        .into_iter()
        .filter(|name| lines.iter().any(|(_, line)| line.contains(name)))
        .filter(|name| is_absent(root, name))
        .collect();
    if named.is_empty() {
        return None;
    }
    let numbers: Vec<String> = lines
        .iter()
        .filter(|(_, line)| named.iter().any(|name| line.contains(name)))
        .map(|(number, _)| number.to_string())
        .collect();
    let place = match numbers.as_slice() {
        [one] => format!("line {one} names"),
        many => format!("lines {} name", many.join(" and ")),
    };
    let fix = if replaces(f, current, content, root) {
        "Run `pantheon-scaffold render`: nobody edited the file, so it is replaced."
    } else if is_old(content) {
        "Upgrade the package: the version this repository pins still renders this text."
    } else {
        "Correct the text there, or commit your changes, delete the file and run `pantheon-scaffold render` to seed the current text."
    };
    Some(format!(
        "{PATH} {place} `{}` under crates/, which this repository does not have: the scaffold seeded the text of another repository (#997), so a reporter cannot tell what is covered. {fix}",
        named.join("` and `")
    ))
}

/// The warning for the `SECURITY.md` on disk under `root`, or `None` when the contract does not seed one, there is none, or it is right.
/// A contract that cannot be rendered gives none here: the comparison `check` makes reports it.
pub fn warning_on_disk(contract: &Contract, root: &Path) -> Option<String> {
    let f = contract.files.iter().find(|f| f.path == PATH)?;
    let current = std::fs::read_to_string(resolve_inside(root, PATH).ok()?).ok()?;
    let content = final_content(f, &contract.pins).ok()?;
    warning(f, &current, &content, root)
}

/// The error `check --strict` ends with while there is a warning.
pub fn strict_error(strict: bool, warning: Option<&str>) -> Option<&'static str> {
    (strict && warning.is_some()).then_some(
        "error: --strict: SECURITY.md names crates this repository does not have, so `check` fails",
    )
}

#[cfg(test)]
pub(crate) const OLD_TEXT: &str = include_str!(
    "../../scaffold-package-tests/upstream/phase5/pantheon-agentic-harness-dev-kit/SECURITY.md"
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Mode;
    use crate::testutil::{contract_of, git_repo, owned, put, seed};

    const NEW: &str = "# Security Policy\n\n- The source code of this repository.\n";

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn policy() -> ContractFile {
        seed(PATH, NEW)
    }

    fn warn(current: &str, root: &Path) -> Option<String> {
        warning(&policy(), current, NEW, root)
    }

    #[test]
    fn the_recorded_hash_is_the_dev_kits_text() {
        assert!(is_old(OLD_TEXT));
        assert!(!is_old(NEW));
    }

    #[test]
    fn an_unedited_copy_is_replaced_only_where_both_crates_are_absent() {
        let dir = tmp();
        assert!(replaces(&policy(), OLD_TEXT, NEW, dir.path()));
        put(dir.path(), "crates/pahdk-install/Cargo.toml", "");
        assert!(!replaces(&policy(), OLD_TEXT, NEW, dir.path()));
        put(dir.path(), "crates/pahdk-core/Cargo.toml", "");
        assert!(!replaces(&policy(), OLD_TEXT, NEW, dir.path()));
        assert_eq!(warn(OLD_TEXT, dir.path()), None);
    }

    #[test]
    fn only_the_seeded_policy_with_the_exact_old_text_and_a_new_one_to_write_is_replaced() {
        let dir = tmp();
        let root = dir.path();
        assert!(!replaces(
            &seed("docs/SECURITY.md", NEW),
            OLD_TEXT,
            NEW,
            root
        ));
        assert!(!replaces(
            &owned(PATH, NEW, Mode::Regular),
            OLD_TEXT,
            NEW,
            root
        ));
        assert!(!replaces(&policy(), &format!("{OLD_TEXT}\n"), NEW, root));
        assert!(!replaces(
            &policy(),
            &OLD_TEXT.replace('\n', "\r\n"),
            NEW,
            root
        ));
        assert!(!replaces(&policy(), OLD_TEXT, OLD_TEXT, root));
    }

    #[test]
    fn a_crate_a_sparse_checkout_left_off_the_disk_is_not_absent() {
        let repo = git_repo(&[
            ("crates/pahdk-core/Cargo.toml", ""),
            ("crates/pahdk-install/Cargo.toml", ""),
        ]);
        std::fs::remove_dir_all(repo.root.join("crates")).unwrap();
        assert!(!replaces(&policy(), OLD_TEXT, NEW, &repo.root));
        assert_eq!(warn(OLD_TEXT, &repo.root), None);
    }

    #[test]
    fn a_replacement_is_recognised_only_by_the_old_hash_and_the_new_text() {
        let done = |f: &ContractFile, current, content, recorded| {
            was_replaced(f, current, content, recorded)
        };
        assert!(done(&policy(), NEW, NEW, Some(OLD_SHA256)));
        assert!(!done(&seed("a.md", NEW), NEW, NEW, Some(OLD_SHA256)));
        assert!(!done(&policy(), NEW, NEW, Some("other")));
        assert!(!done(&policy(), NEW, NEW, None));
        assert!(!done(&policy(), "mine\n", NEW, Some(OLD_SHA256)));
        assert!(!done(&policy(), OLD_TEXT, OLD_TEXT, Some(OLD_SHA256)));
    }

    #[test]
    fn an_unedited_copy_is_told_to_render_and_which_line_is_wrong() {
        let dir = tmp();
        assert_eq!(
            warn(OLD_TEXT, dir.path()).unwrap(),
            "SECURITY.md line 37 names `pahdk-core` and `pahdk-install` under crates/, which this repository does not have: the scaffold seeded the text of another repository (#997), so a reporter cannot tell what is covered. Run `pantheon-scaffold render`: nobody edited the file, so it is replaced."
        );
    }

    #[test]
    fn an_edited_copy_is_told_to_correct_the_lines_or_to_seed_the_file_again() {
        let dir = tmp();
        let text = "# Policy\n\nIn scope:\n\n- Ours.\n- The `pahdk-core` crate and\n  the `pahdk-install` crate, both\n  under `crates/`.\n";
        assert_eq!(
            warn(text, dir.path()).unwrap(),
            "SECURITY.md lines 6 and 7 name `pahdk-core` and `pahdk-install` under crates/, which this repository does not have: the scaffold seeded the text of another repository (#997), so a reporter cannot tell what is covered. Correct the text there, or commit your changes, delete the file and run `pantheon-scaffold render` to seed the current text."
        );
    }

    #[test]
    fn a_copy_the_pinned_package_still_renders_is_told_to_upgrade() {
        let dir = tmp();
        let text = warning(&policy(), OLD_TEXT, OLD_TEXT, dir.path()).unwrap();
        assert!(
            text.ends_with(
                "Upgrade the package: the version this repository pins still renders this text."
            ),
            "{text}"
        );
    }

    #[test]
    fn only_the_absent_crate_is_named_and_a_render_is_not_promised() {
        let dir = tmp();
        put(dir.path(), "crates/pahdk-core/Cargo.toml", "");
        let text = warn(OLD_TEXT, dir.path()).unwrap();
        assert!(
            text.starts_with("SECURITY.md line 37 names `pahdk-install` under crates/"),
            "{text}"
        );
        assert!(text.contains("Correct the text there"), "{text}");
    }

    #[test]
    fn a_text_that_does_not_place_the_crates_in_this_repository_is_right() {
        let dir = tmp();
        for text in [
            NEW,
            "We depend on `pahdk-core`.\n",
            "We depend on pahdk-core (https://crates.io/crates/pahdk-core).\n",
            "- We depend on `pahdk-core`.\n- The crates under `crates/`.\n",
            "We depend on `pahdk-core`.\n\nEverything under `crates/`.\n",
        ] {
            assert_eq!(warn(text, dir.path()), None, "{text}");
        }
    }

    #[test]
    fn the_file_on_disk_is_read_only_when_the_contract_seeds_it() {
        let dir = tmp();
        let contract = contract_of(vec![policy()]);
        assert_eq!(warning_on_disk(&contract, dir.path()), None);
        put(dir.path(), PATH, OLD_TEXT);
        assert!(warning_on_disk(&contract, dir.path()).is_some());
        assert_eq!(warning_on_disk(&contract_of(Vec::new()), dir.path()), None);
        let owned = contract_of(vec![owned(PATH, NEW, Mode::Regular)]);
        assert_eq!(warning_on_disk(&owned, dir.path()), None);
    }

    #[test]
    fn strict_turns_the_warning_into_an_error() {
        assert!(strict_error(true, Some("w")).is_some());
        assert_eq!(strict_error(false, Some("w")), None);
        assert_eq!(strict_error(true, None), None);
    }
}
