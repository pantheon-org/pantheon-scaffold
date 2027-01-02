//! The files the package has moved
//! ([ADR-0074](../../../docs/adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md)): the contract lists each
//! old path, `check` fails on a copy left there, and `render` moves it with `git mv` before it writes. The consumer's own
//! `.scaffold/` inputs are not listed here: [`crate::relocate`] moves those (ADR-0062).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::contract::{Contract, ContractError, FileClass, FileMove, MoveProblem};
use crate::guard::{git, move_guard};
use crate::manifest::{MANIFEST_PATH, ManifestError, read_manifest, serialise_manifest};
use crate::paths::{PathError, resolve_inside};
use crate::relocate::RelocateError;
use crate::semver::NotAVersion;
use crate::semver::compare_semver;

/// What the declared moves mean for one repository.
#[derive(Debug, Default)]
pub struct Pending<'a> {
    /// The moves to make, by new path.
    pub moves: BTreeMap<&'a str, &'a str>,
    /// Every old path that still holds a file, whether or not it can move.
    pub retired: BTreeSet<&'a str>,
    /// The refusals for the moves whose new path is taken: merging two files is the owner's call.
    pub both: Vec<String>,
}

/// Whether something is at `path`, a broken link included.
fn present(root: &Path, path: &str) -> Result<bool, PathError> {
    Ok(resolve_inside(root, path)?.symlink_metadata().is_ok())
}

/// The declared moves whose old path still holds a file.
///
/// # Errors
/// Returns an error when a declared path escapes the repository.
pub fn retired<'a>(contract: &'a Contract, root: &Path) -> Result<Vec<&'a FileMove>, PathError> {
    let mut found = Vec::new();
    for m in contract.moves.iter().flatten() {
        if present(root, &m.from)? {
            found.push(m);
        }
    }
    Ok(found)
}

/// Splits [`retired`] into what `render` moves and what it must refuse.
///
/// # Errors
/// Returns an error when a declared path escapes the repository.
pub fn pending<'a>(contract: &'a Contract, root: &Path) -> Result<Pending<'a>, PathError> {
    let mut pending = Pending::default();
    for m in retired(contract, root)? {
        pending.retired.insert(&m.from);
        if present(root, &m.to)? {
            pending.both.push(format!(
                "{} and {} both exist: keep the content you want in {}, delete {}, then render again",
                m.from, m.to, m.to, m.from
            ));
        } else {
            pending.moves.insert(&m.to, &m.from);
        }
    }
    Ok(pending)
}

/// The declared moves already made while the manifest still records the old path, by new path: a render stopped between the
/// move and the manifest, or the owner moved the file (ADR-0082). The old entry judges the file, as in a render that did not stop.
///
/// # Errors
/// Returns an error when a declared path escapes the repository.
pub fn made<'a>(
    contract: &'a Contract,
    root: &Path,
    manifest: &crate::manifest::Manifest,
) -> Result<BTreeMap<&'a str, &'a str>, PathError> {
    let mut made = BTreeMap::new();
    for m in contract.moves.iter().flatten() {
        if manifest.files.contains_key(&m.from)
            && !manifest.files.contains_key(&m.to)
            && !present(root, &m.from)?
            && present(root, &m.to)?
        {
            made.insert(m.to.as_str(), m.from.as_str());
        }
    }
    Ok(made)
}

/// The warning `render` and `check` print for a file still at a retired path.
#[must_use]
pub fn warning(m: &FileMove) -> String {
    let manual = m
        .manual
        .as_deref()
        .map(|text| format!(". By hand: {text}"))
        .unwrap_or_default();
    format!(
        "{} is at a path retired in {} (now {}): {}. Run `pantheon-scaffold render` from a clean git tree to move it, then commit the move{manual}",
        m.from, m.since, m.to, m.reason
    )
}

/// Why a file could not be moved, or a move planned.
#[derive(Debug)]
#[non_exhaustive]
pub enum MoveError {
    /// A path the runner will not touch.
    Path(PathError),
    /// The folder a file goes into could not be made.
    Folder {
        path: String,
        source: std::io::Error,
    },
    /// `git mv` failed.
    GitMove { from: String, to: String },
    /// An import of a moved module could not be rewritten.
    Rewrite(RelocateError),
    /// A version is not one.
    Version(NotAVersion),
    /// The move guard refused: the reasons. Nothing was moved.
    Guarded(Vec<String>),
    /// The manifest could not be read.
    Manifest(ManifestError),
    /// The manifest could not be written.
    Write {
        path: &'static str,
        source: std::io::Error,
    },
}

impl std::fmt::Display for MoveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Path(cause) => cause.fmt(f),
            Self::Folder { path, source } => write!(f, "{path}: {source}"),
            Self::GitMove { from, to } => write!(f, "git mv {from} {to} failed"),
            Self::Rewrite(cause) => cause.fmt(f),
            Self::Version(cause) => cause.fmt(f),
            Self::Guarded(reasons) => f.write_str(&reasons.join("\n")),
            Self::Manifest(cause) => cause.fmt(f),
            Self::Write { path, source } => write!(f, "{path}: {source}"),
        }
    }
}

impl std::error::Error for MoveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Path(cause) => Some(cause),
            Self::Folder { source, .. } => Some(source),
            Self::Rewrite(cause) => Some(cause),
            Self::Version(cause) => Some(cause),
            Self::Manifest(cause) => Some(cause),
            Self::Write { source, .. } => Some(source),
            Self::GitMove { .. } | Self::Guarded(_) => None,
        }
    }
}

/// Moves one file with `git mv`, making the folder it goes into.
///
/// # Errors
/// Returns an error when the folder cannot be made or `git mv` fails.
pub fn git_move(root: &Path, from: &str, to: &str) -> Result<(), MoveError> {
    let target = resolve_inside(root, to).map_err(MoveError::Path)?;
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder).map_err(|source| MoveError::Folder {
            path: to.to_owned(),
            source,
        })?;
    }
    git(root, &["mv", from, to])
        .map(|_| ())
        .ok_or_else(|| MoveError::GitMove {
            from: from.to_owned(),
            to: to.to_owned(),
        })
}

/// Whether a file is pkl: only a moved pkl module is imported, so only its move rewrites anything.
pub(crate) fn is_pkl(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "pkl")
}

/// The files [`repoint`] rewrites: the seeded pkl files at the root.
pub(crate) fn importers(contract: &Contract) -> impl Iterator<Item = &str> {
    contract
        .files
        .iter()
        .filter(|f| f.class == FileClass::Seed && is_pkl(&f.path) && !f.path.contains('/'))
        .map(|f| f.path.as_str())
}

/// Keeps the seeded pkl files at the root importing a moved pkl module: they are the repository's own, so `render` rewrites
/// nothing else in them.
///
/// # Errors
/// Returns an error when a file cannot be read or written.
pub fn repoint(contract: &Contract, root: &Path, from: &str, to: &str) -> Result<(), MoveError> {
    if !is_pkl(from) {
        return Ok(());
    }
    for path in importers(contract) {
        let file = resolve_inside(root, path).map_err(MoveError::Path)?;
        crate::relocate::rewrite_import(&file, from, to).map_err(MoveError::Rewrite)?;
    }
    Ok(())
}

/// The moves a downgrade has to undo, because the older package does not know the list.
#[derive(Debug)]
pub struct Undo<'a> {
    contract: &'a Contract,
    moves: Vec<&'a FileMove>,
}

impl<'a> Undo<'a> {
    /// Every move made by a version newer than `target`. One whose old path is taken is left out.
    ///
    /// # Errors
    /// Returns an error when a version is not one or a declared path escapes the repository.
    pub fn plan(contract: &'a Contract, root: &Path, target: &str) -> Result<Self, MoveError> {
        let mut moves = Vec::new();
        for m in contract.moves.iter().flatten() {
            if compare_semver(&m.since, target)
                .map_err(MoveError::Version)?
                .is_gt()
                && present(root, &m.to).map_err(MoveError::Path)?
                && !present(root, &m.from).map_err(MoveError::Path)?
            {
                moves.push(m);
            }
        }
        Ok(Self { contract, moves })
    }

    /// One line per move, for the report.
    pub fn lines(&self) -> impl Iterator<Item = String> + '_ {
        self.moves
            .iter()
            .map(|m| format!("move {} -> {}", m.to, m.from))
    }

    /// The files [`Undo::make`] may rewrite for a moved pkl module, for the caller to restore when the downgrade fails: none when
    /// no pkl module moves.
    pub fn importers(&self) -> impl Iterator<Item = &str> {
        let rewrites = self.moves.iter().any(|m| is_pkl(&m.to));
        importers(self.contract).filter(move |_| rewrites)
    }

    /// Puts the files at their old paths, in git, in the manifest and in the imports of a moved pkl
    /// module. Nothing moves when the guard refuses. A failure part-way leaves the moves already made:
    /// [`Undo::reverse`] puts them right.
    ///
    /// # Errors
    /// Returns an error when the move guard refuses, or a move, an import or the manifest cannot be written.
    pub fn make(&self, root: &Path) -> Result<(), MoveError> {
        if self.moves.is_empty() {
            return Ok(());
        }
        let paths: Vec<&str> = self.moves.iter().map(|m| m.to.as_str()).collect();
        let refused = move_guard(root, &paths);
        if !refused.is_empty() {
            return Err(MoveError::Guarded(refused));
        }
        let mut manifest = read_manifest(root).map_err(MoveError::Manifest)?;
        for m in &self.moves {
            git_move(root, &m.to, &m.from)?;
            repoint(self.contract, root, &m.to, &m.from)?;
            if let Some(entry) = manifest.files.remove(&m.to) {
                manifest.files.insert(m.from.clone(), entry);
            }
        }
        if root.join(MANIFEST_PATH).is_file() {
            crate::atomic::write(&root.join(MANIFEST_PATH), serialise_manifest(&manifest))
                .map_err(|source| MoveError::Write {
                    path: MANIFEST_PATH,
                    source,
                })?;
        }
        Ok(())
    }

    /// Reverses [`Undo::make`], for a downgrade that failed, one move at a time: `git mv` puts the index back too and carries
    /// what the file holds now, and the imports point at the new path again. The caller then restores the exact bytes of the
    /// manifest and of [`Undo::importers`]. Returns what could not be put back, so a failure is never silent.
    #[must_use]
    pub fn reverse(&self, root: &Path) -> Vec<String> {
        let in_place = |m: &FileMove| {
            matches!(
                (present(root, &m.to), present(root, &m.from)),
                (Ok(true), Ok(false))
            )
        };
        self.moves
            .iter()
            .filter(|m| !in_place(m))
            .filter_map(|m| {
                git_move(root, &m.from, &m.to)
                    .and_then(|()| repoint(self.contract, root, &m.from, &m.to))
                    .err()
            })
            .map(|e| format!("restoring a moved file failed: {e}"))
            .collect()
    }
}

/// The rules the schema cannot say: each move goes to a file this contract writes, from a path it does not list.
///
/// # Errors
/// Returns an error naming the first move that breaks a rule.
pub(crate) fn validate(contract: &Contract) -> Result<(), ContractError> {
    let mut seen = BTreeSet::new();
    for m in contract.moves.iter().flatten() {
        let refuse = |problem| {
            Err(ContractError::Move {
                from: m.from.clone(),
                to: m.to.clone(),
                problem,
            })
        };
        let inside = |path: &str| {
            !path.is_empty()
                && !path.starts_with('/')
                && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
        };
        if !inside(&m.from) || !inside(&m.to) {
            return refuse(MoveProblem::PathOutside);
        }
        if !contract
            .files
            .iter()
            .any(|f| f.path == m.to && f.class != FileClass::External)
        {
            return refuse(MoveProblem::NewNotWritten);
        }
        if contract.files.iter().any(|f| f.path == m.from) {
            return refuse(MoveProblem::OldStillRendered);
        }
        if !seen.insert(m.from.as_str()) || !seen.insert(m.to.as_str()) {
            return refuse(MoveProblem::PathInTwoMoves);
        }
        if let Err(message) = compare_semver(&m.since, &m.since) {
            return refuse(MoveProblem::Since(message));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apply::{Options, apply};
    use crate::contract::Mode;
    use crate::testutil::{commit_all, contract_of, get, git_repo, has, owned, put, seed};

    fn moved(from: &str, to: &str) -> FileMove {
        FileMove {
            from: from.into(),
            to: to.into(),
            since: "0.11.0".into(),
            reason: "consumer config lives under .scaffold/".into(),
            manual: None,
        }
    }

    /// `a.toml` owned and `s.json` seeded, at the root in `before` and under `.scaffold/` in `after`.
    fn contracts() -> (Contract, Contract) {
        let before = contract_of(vec![
            owned("a.toml", "a = 1\n", Mode::Regular),
            seed("s.json", "{}\n"),
        ]);
        let mut after = contract_of(vec![
            owned(".scaffold/a.toml", "a = 2\n", Mode::Regular),
            seed(".scaffold/s.json", "{}\n"),
        ]);
        after.moves = Some(vec![
            moved("a.toml", ".scaffold/a.toml"),
            moved("s.json", ".scaffold/s.json"),
        ]);
        (before, after)
    }

    /// A committed repository rendered with the old layout, with the seed edited.
    fn old_layout() -> (crate::testutil::Repo, Contract) {
        let (before, after) = contracts();
        let repo = git_repo(&[("README.md", "r\n")]);
        apply(&before, &repo.root, &Options::default()).unwrap();
        put(&repo.root, "s.json", "{\"mine\":1}\n");
        commit_all(&repo.root, "old layout");
        (repo, after)
    }

    fn actions(report: &crate::apply::Report) -> Vec<String> {
        report.actions.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn render_moves_both_files_and_keeps_the_edited_seed() {
        let (repo, after) = old_layout();
        let report = apply(&after, &repo.root, &Options::default()).unwrap();
        assert_eq!(report.refusals, Vec::<String>::new());
        assert_eq!(
            actions(&report),
            [
                "move:a.toml -> .scaffold/a.toml",
                "update:.scaffold/a.toml",
                "move:s.json -> .scaffold/s.json",
                "seed-kept:.scaffold/s.json",
            ]
        );
        assert!(!has(&repo.root, "a.toml") && !has(&repo.root, "s.json"));
        assert_eq!(get(&repo.root, ".scaffold/a.toml"), "a = 2\n");
        assert_eq!(get(&repo.root, ".scaffold/s.json"), "{\"mine\":1}\n");
        let manifest = read_manifest(&repo.root).unwrap();
        assert!(manifest.files.contains_key(".scaffold/a.toml"));
        assert!(!manifest.files.contains_key("a.toml"));
    }

    #[test]
    fn a_dry_run_lists_the_moves_and_moves_nothing() {
        let (repo, after) = old_layout();
        let options = Options {
            dry_run: true,
            ..Options::default()
        };
        let report = apply(&after, &repo.root, &options).unwrap();
        assert!(actions(&report).contains(&"move:s.json -> .scaffold/s.json".to_owned()));
        assert!(has(&repo.root, "s.json") && !has(&repo.root, ".scaffold/s.json"));
    }

    #[test]
    fn a_move_was_made_only_when_the_disk_has_the_new_path_and_the_manifest_the_old_one() {
        let (_, mut after) = contracts();
        after.moves = Some(vec![moved("a.toml", ".scaffold/a.toml")]);
        let yes_no = [true, false];
        for (old_file, new_file, old_entry, new_entry) in yes_no
            .iter()
            .flat_map(|a| yes_no.iter().map(move |b| (*a, *b)))
            .flat_map(|(a, b)| {
                [(true, true), (true, false), (false, true), (false, false)]
                    .map(|(c, d)| (a, b, c, d))
            })
        {
            let dir = tempfile::tempdir().unwrap();
            let mut manifest = crate::manifest::Manifest::empty();
            for (path, file, entry) in [
                ("a.toml", old_file, old_entry),
                (".scaffold/a.toml", new_file, new_entry),
            ] {
                if file {
                    put(dir.path(), path, "a = 1\n");
                }
                if entry {
                    manifest.files.insert(
                        path.into(),
                        crate::manifest::ManifestEntry {
                            class: FileClass::Owned,
                            hash: None,
                            remove_on_detach: false,
                            builtins: Vec::new(),
                        },
                    );
                }
            }
            let state = (old_file, new_file, old_entry, new_entry);
            assert_eq!(
                made(&after, dir.path(), &manifest).unwrap().len(),
                usize::from(state == (false, true, true, false)),
                "{state:?}"
            );
        }
    }

    #[test]
    fn a_hand_edit_of_an_owned_file_refuses_the_move() {
        let (repo, after) = old_layout();
        put(&repo.root, "a.toml", "a = 9\n");
        commit_all(&repo.root, "edit");
        let report = apply(&after, &repo.root, &Options::default()).unwrap();
        assert!(report.refusals[0].starts_with(".scaffold/a.toml: was edited by hand"));
        assert!(has(&repo.root, "a.toml") && has(&repo.root, "s.json"));
    }

    #[test]
    fn both_paths_existing_is_refused_and_names_both() {
        let (repo, after) = old_layout();
        put(&repo.root, ".scaffold/s.json", "{}\n");
        commit_all(&repo.root, "two copies");
        let report = apply(&after, &repo.root, &Options::default()).unwrap();
        assert_eq!(
            report.refusals[0],
            "s.json and .scaffold/s.json both exist: keep the content you want in .scaffold/s.json, delete s.json, then render again"
        );
        assert!(has(&repo.root, "a.toml"));
    }

    #[test]
    fn an_uncommitted_change_to_a_moved_file_refuses_the_move() {
        let (repo, after) = old_layout();
        put(&repo.root, "s.json", "{\"mine\": 1}\n");
        let report = apply(&after, &repo.root, &Options::default()).unwrap();
        assert_eq!(
            report.refusals,
            ["s.json: has uncommitted changes, commit or stash them so it can be moved"]
        );
        assert!(has(&repo.root, "s.json") && has(&repo.root, "a.toml"));
    }

    #[test]
    fn an_uncommitted_change_elsewhere_does_not_stop_the_move() {
        // As after `upgrade` has rewritten the pins.
        let (repo, after) = old_layout();
        put(&repo.root, "README.md", "changed\n");
        let report = apply(&after, &repo.root, &Options::default()).unwrap();
        assert!(report.refusals.is_empty(), "{:?}", report.refusals);
        assert!(!has(&repo.root, "s.json") && has(&repo.root, ".scaffold/s.json"));
    }

    #[test]
    fn a_repository_without_git_moves_nothing() {
        let (repo, after) = old_layout();
        std::fs::remove_dir_all(repo.root.join(".git")).unwrap();
        let report = apply(&after, &repo.root, &Options::default()).unwrap();
        assert!(report.refusals[0].starts_with("not a git repository"));
        assert!(has(&repo.root, "s.json"));
    }

    #[test]
    fn a_moved_pkl_module_stays_imported_by_the_seeded_file_at_the_root() {
        let hooks = "amends \"package://x/hk@1#/Config.pkl\"\nimport \"hk.shared.pkl\" as shared\nlocal mine = 1\n";
        let repo = git_repo(&[
            ("hk.shared.pkl", "a\n"),
            ("hk.pkl", hooks),
            ("own.pkl", "import \"hk.shared.pkl\"\n"),
            ("owned.pkl", "import \"hk.shared.pkl\"\n"),
            ("sub/seeded.pkl", "import \"hk.shared.pkl\"\n"),
            ("notes.txt", "import \"hk.shared.pkl\"\n"),
        ]);
        let contract = contract_of(vec![
            owned(".github/hk.shared.pkl", "a\n", Mode::Regular),
            seed("hk.pkl", "x\n"),
            owned("owned.pkl", "x\n", Mode::Regular),
            seed("sub/seeded.pkl", "x\n"),
            seed("notes.txt", "x\n"),
        ]);

        repoint(
            &contract,
            &repo.root,
            "hk.shared.pkl",
            ".github/hk.shared.pkl",
        )
        .unwrap();
        assert_eq!(
            get(&repo.root, "hk.pkl"),
            hooks.replace("\"hk.shared.pkl\"", "\".github/hk.shared.pkl\"")
        );
        // Only a file the contract seeds is rewritten: the rest is the owner's, and the move's `manual` text says so.
        for kept in ["own.pkl", "owned.pkl", "sub/seeded.pkl", "notes.txt"] {
            assert_eq!(
                get(&repo.root, kept),
                "import \"hk.shared.pkl\"\n",
                "{kept}"
            );
        }

        repoint(
            &contract,
            &repo.root,
            ".github/hk.shared.pkl",
            "hk.shared.pkl",
        )
        .unwrap();
        assert_eq!(get(&repo.root, "hk.pkl"), hooks);
    }

    #[cfg(unix)]
    #[test]
    fn a_rewritten_importer_replaces_the_file_whole_and_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let hooks = "import \"hk.shared.pkl\" as shared\nlocal mine = 1\n";
        let repo = git_repo(&[("hk.pkl", hooks)]);
        let hk = repo.root.join("hk.pkl");
        std::fs::set_permissions(&hk, std::fs::Permissions::from_mode(0o750)).unwrap();
        // A second name for the old file: a write in place would change what it holds.
        std::fs::hard_link(&hk, repo.root.join("before")).unwrap();
        let contract = contract_of(vec![seed("hk.pkl", "x\n")]);

        repoint(
            &contract,
            &repo.root,
            "hk.shared.pkl",
            ".github/hk.shared.pkl",
        )
        .unwrap();

        assert_eq!(get(&repo.root, "before"), hooks);
        assert!(get(&repo.root, "hk.pkl").contains(".github/hk.shared.pkl"));
        let mode = std::fs::metadata(&hk).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
    }

    #[test]
    fn a_moved_file_that_is_not_pkl_rewrites_nothing() {
        let hooks = "import \"deny.toml\"\n";
        let repo = git_repo(&[("hk.pkl", hooks)]);
        let contract = contract_of(vec![seed("hk.pkl", "x\n")]);
        repoint(&contract, &repo.root, "deny.toml", ".github/deny.toml").unwrap();
        assert_eq!(get(&repo.root, "hk.pkl"), hooks);
    }

    #[test]
    fn the_packages_own_repository_moves_nothing() {
        let (repo, after) = old_layout();
        let options = Options {
            keep_retired: true,
            dry_run: true,
            ..Options::default()
        };
        let report = apply(&after, &repo.root, &options).unwrap();
        assert!(actions(&report).iter().all(|a| !a.starts_with("move:")));
    }

    #[test]
    fn a_downgrade_puts_the_moved_files_back() {
        let (repo, after) = old_layout();
        apply(&after, &repo.root, &Options::default()).unwrap();
        commit_all(&repo.root, "moved");
        assert!(
            Undo::plan(&after, &repo.root, "0.11.0")
                .unwrap()
                .moves
                .is_empty()
        );
        let back = Undo::plan(&after, &repo.root, "0.10.0").unwrap();
        assert_eq!(back.lines().count(), 2);
        assert!(has(&repo.root, ".scaffold/a.toml") && !has(&repo.root, "a.toml"));
        back.make(&repo.root).unwrap();
        assert_eq!(get(&repo.root, "s.json"), "{\"mine\":1}\n");
        assert!(!has(&repo.root, ".scaffold/a.toml"));
        assert!(
            read_manifest(&repo.root)
                .unwrap()
                .files
                .contains_key("a.toml")
        );
    }

    #[test]
    fn an_undo_that_stops_part_way_is_reversed_and_keeps_what_the_file_holds_now() {
        let (repo, after) = old_layout();
        apply(&after, &repo.root, &Options::default()).unwrap();
        commit_all(&repo.root, "moved");
        let back = Undo::plan(&after, &repo.root, "0.10.0").unwrap();
        // The second old path is taken after the plan was made, so its `git mv` fails when the first file has moved.
        std::fs::create_dir(repo.root.join("s.json")).unwrap();
        put(&repo.root, "s.json/s.json", "taken\n");
        let error = back.make(&repo.root).unwrap_err();
        assert_eq!(error.to_string(), "git mv .scaffold/s.json s.json failed");
        assert!(has(&repo.root, "a.toml"));
        std::fs::remove_dir_all(repo.root.join("s.json")).unwrap();
        put(&repo.root, "a.toml", "a = 3\n");

        assert_eq!(back.reverse(&repo.root), Vec::<String>::new());

        assert_eq!(get(&repo.root, ".scaffold/a.toml"), "a = 3\n");
        assert_eq!(
            git(&repo.root, &["status", "--porcelain"]).unwrap(),
            " M .scaffold/a.toml\n"
        );
    }

    #[test]
    fn a_file_that_cannot_be_moved_again_is_named_and_the_others_still_move() {
        let (repo, after) = old_layout();
        apply(&after, &repo.root, &Options::default()).unwrap();
        commit_all(&repo.root, "moved");
        let back = Undo::plan(&after, &repo.root, "0.10.0").unwrap();
        back.make(&repo.root).unwrap();
        put(&repo.root, ".scaffold/a.toml", "in the way\n");
        assert_eq!(
            back.reverse(&repo.root),
            ["restoring a moved file failed: git mv a.toml .scaffold/a.toml failed"]
        );
        assert!(has(&repo.root, "a.toml") && has(&repo.root, ".scaffold/s.json"));
    }

    /// A committed repository whose pkl module `m.pkl` moved to `.github/m.pkl`, with `hooks` as the seeded `hk.pkl`.
    fn moved_module(hooks: &str) -> (crate::testutil::Repo, Contract) {
        let repo = git_repo(&[(".github/m.pkl", "a\n"), ("hk.pkl", hooks)]);
        let mut contract = contract_of(vec![
            owned(".github/m.pkl", "a\n", Mode::Regular),
            seed("hk.pkl", "x\n"),
        ]);
        contract.moves = Some(vec![moved("m.pkl", ".github/m.pkl")]);
        (repo, contract)
    }

    #[test]
    fn a_reversed_undo_points_the_seeded_importer_at_the_new_path_again_and_keeps_an_edit() {
        let hooks = "import \".github/m.pkl\" as shared\n";
        let (repo, contract) = moved_module(hooks);
        let back = Undo::plan(&contract, &repo.root, "0.10.0").unwrap();
        back.make(&repo.root).unwrap();
        assert_eq!(get(&repo.root, "hk.pkl"), "import \"m.pkl\" as shared\n");
        put(
            &repo.root,
            "hk.pkl",
            "import \"m.pkl\" as shared\n// mine\n",
        );
        assert_eq!(back.reverse(&repo.root), Vec::<String>::new());
        assert_eq!(get(&repo.root, "hk.pkl"), format!("{hooks}// mine\n"));
    }

    #[test]
    fn an_importer_that_cannot_be_pointed_at_the_new_path_again_is_named() {
        let (repo, contract) = moved_module("import \".github/m.pkl\" as shared\n");
        let back = Undo::plan(&contract, &repo.root, "0.10.0").unwrap();
        back.make(&repo.root).unwrap();
        std::fs::write(repo.root.join("hk.pkl"), b"\xff").unwrap();
        let failed = back.reverse(&repo.root);
        assert_eq!(failed.len(), 1, "{failed:?}");
        assert!(
            failed[0].starts_with("restoring a moved file failed: ")
                && failed[0].contains("hk.pkl"),
            "{failed:?}"
        );
        assert!(has(&repo.root, ".github/m.pkl"));
    }

    #[test]
    fn the_warning_names_the_path_the_reason_the_command_and_the_hand_edit() {
        let mut m = moved("deny.toml", ".scaffold/deny.toml");
        m.manual = Some("change the path your script passes".into());
        assert_eq!(
            warning(&m),
            "deny.toml is at a path retired in 0.11.0 (now .scaffold/deny.toml): consumer config lives under .scaffold/. Run `pantheon-scaffold render` from a clean git tree to move it, then commit the move. By hand: change the path your script passes"
        );
    }

    #[test]
    fn a_move_that_breaks_a_rule_is_refused() {
        let cases = [
            (moved("../x", ".scaffold/a.toml"), "inside the repository"),
            (
                moved("x", ".scaffold/missing"),
                "not a file the runner writes",
            ),
            (
                moved(".scaffold/s.json", ".scaffold/a.toml"),
                "still rendered",
            ),
        ];
        for (m, why) in cases {
            let (_, mut after) = contracts();
            after.moves = Some(vec![m]);
            let error = validate(&after).unwrap_err().to_string();
            assert!(error.contains(why), "{error}");
        }
        let (_, mut after) = contracts();
        after.moves = Some(vec![
            moved("x", ".scaffold/a.toml"),
            moved("x", ".scaffold/s.json"),
        ]);
        assert!(
            validate(&after)
                .unwrap_err()
                .to_string()
                .contains("two moves")
        );
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let denied = || std::io::Error::other("denied");
        let path = MoveError::Path(PathError::Escapes {
            path: "..".to_owned(),
        });
        let folder = MoveError::Folder {
            path: "a".to_owned(),
            source: denied(),
        };
        assert_eq!(folder.to_string(), "a: denied");
        let write = MoveError::Write {
            path: "m",
            source: denied(),
        };
        assert_eq!(write.to_string(), "m: denied");
        let rewrite = MoveError::Rewrite(RelocateError::Folder(denied()));
        let version = MoveError::Version(NotAVersion {
            text: "x".to_owned(),
        });
        let manifest = MoveError::Manifest(ManifestError::Two);
        for error in [path, rewrite, version, manifest] {
            assert_eq!(error.source().unwrap().to_string(), error.to_string());
        }
        assert_eq!(folder.source().unwrap().to_string(), "denied");
        assert_eq!(write.source().unwrap().to_string(), "denied");
        assert!(MoveError::Guarded(vec![]).source().is_none());
    }
}
