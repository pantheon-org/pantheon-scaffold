//! What is on disk and in git for each linked worktree: whose it is, where its work stands, what it holds uncommitted and
//! how much build output it carries. Nothing here changes anything.

use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::git::Git;

/// The signature a cargo `target/CACHEDIR.TAG` starts with: the one proof that a folder is cargo's build output.
const CACHEDIR_SIGNATURE: &str = "Signature: 8a477f597d28d172789f06886806bc55";

/// Whether a directory is a worktree of this repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Provenance {
    /// Its `.git` file points into this repository's own worktree records.
    Ours,
    /// Git lists it, but the directory is gone.
    Missing,
    /// It is not provably this repository's, for the reason given.
    NotOurs(String),
}

/// Where the work in a worktree stands against the base branch and the remotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    /// Its commit is part of the base branch.
    Merged,
    /// Every commit has its change on the base branch under another hash, as a squash or cherry-pick leaves it.
    Applied,
    /// A merged pull request had this commit as its head.
    PullRequestMerged,
    /// On a remote branch, not merged yet.
    Pushed,
    /// This many commits are on no remote at all.
    LocalOnly(usize),
}

impl State {
    /// Work that has landed, so the checkout holds nothing the base branch lacks.
    pub(crate) fn is_finished(self) -> bool {
        match self {
            Self::Merged | Self::Applied | Self::PullRequestMerged => true,
            Self::Pushed | Self::LocalOnly(_) => false,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Merged => "merged",
            Self::Applied => "applied",
            Self::PullRequestMerged => "pr-merged",
            Self::Pushed => "pushed",
            Self::LocalOnly(_) => "local-only",
        }
    }
}

/// One linked worktree.
#[derive(Debug, Clone)]
pub(crate) struct Worktree {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) branch: Option<String>,
    pub(crate) locked: bool,
    pub(crate) provenance: Provenance,
    /// None when the worktree was not analysed: its directory is missing or not provably ours.
    pub(crate) state: Option<State>,
    pub(crate) modified: usize,
    pub(crate) untracked: usize,
    pub(crate) target_bytes: u64,
    /// The first path under the worktree owned by a user other than the one who owns the checkout.
    pub(crate) foreign: Option<PathBuf>,
}

/// Why a directory under `.opencode/worktrees/` that git does not list is left alone or may be swept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unclaimed {
    /// Only cargo build output is left in it, so the output can be swept.
    Sweepable,
    /// It has its own `.git` directory: a clone of its own, never touched.
    IndependentClone,
    /// It has a `.git` file that this repository does not know.
    NotRegistered,
    /// A `target` folder is there, but nothing says cargo wrote it.
    NotCargoTarget,
    /// A `target` folder is there beside other files, so the directory is not only build output.
    HoldsOtherFiles,
}

impl Unclaimed {
    pub(crate) fn reason(&self) -> &'static str {
        match self {
            Self::Sweepable => "only build output is left",
            Self::IndependentClone => "independent clone",
            Self::NotRegistered => "not a worktree of this repository",
            Self::NotCargoTarget => "not a cargo target",
            Self::HoldsOtherFiles => "holds files besides target",
        }
    }
}

/// A directory under `.opencode/worktrees/` that no worktree of this repository claims.
#[derive(Debug, Clone)]
pub(crate) struct Stray {
    pub(crate) path: PathBuf,
    pub(crate) kind: Unclaimed,
    pub(crate) target_bytes: u64,
}

/// Everything the commands print or decide from.
#[derive(Debug)]
pub(crate) struct Inventory {
    /// The main checkout, where git is run to change things.
    pub(crate) main: PathBuf,
    pub(crate) worktrees: Vec<Worktree>,
    pub(crate) strays: Vec<Stray>,
}

/// One block of `git worktree list --porcelain`.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) path: PathBuf,
    pub(crate) branch: Option<String>,
    pub(crate) locked: bool,
}

/// The blocks of `git worktree list --porcelain`, the main checkout first.
pub(crate) fn parse_porcelain(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut current: Option<Entry> = None;
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            entries.extend(current.take());
            current = Some(Entry {
                path: PathBuf::from(path),
                ..Entry::default()
            });
        } else if let Some(entry) = current.as_mut() {
            if let Some(branch) = line.strip_prefix("branch ") {
                entry.branch = Some(
                    branch
                        .strip_prefix("refs/heads/")
                        .unwrap_or(branch)
                        .to_owned(),
                );
            } else if line == "locked" || line.starts_with("locked ") {
                entry.locked = true;
            }
        }
    }
    entries.extend(current);
    entries
}

/// Reads the linked worktrees of the repository `root` belongs to, and the directories no worktree claims.
///
/// `gh` is the program that answers whether a pull request for a branch was merged with this commit as its head.
pub(crate) fn gather(git: &Git, gh: &str, root: &Path, base: &str) -> Result<Inventory, String> {
    let verified = format!("{base}^{{commit}}");
    git.run(root, &["rev-parse", "--verify", "--quiet", &verified])
        .map_err(|_| {
            format!("{base} does not exist here; fetch it (git fetch origin main) or pass --base")
        })?;
    let listing = git.run(root, &["worktree", "list", "--porcelain"])?;
    let mut entries = parse_porcelain(&listing).into_iter();
    let main = entries
        .next()
        .ok_or_else(|| "git worktree list printed no worktree".to_owned())?
        .path;
    let common = canonical(Path::new(&git.run(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?));
    let owner = owner_of(&main);

    let mut worktrees = Vec::new();
    let mut claimed = Vec::new();
    for entry in entries {
        claimed.push(canonical(&entry.path));
        worktrees.push(describe(git, gh, &main, &common, owner, base, entry));
    }
    worktrees.sort_by(|a, b| a.name.cmp(&b.name));
    let strays = strays(&main.join(".opencode/worktrees"), &claimed, owner);
    Ok(Inventory {
        main,
        worktrees,
        strays,
    })
}

fn describe(
    git: &Git,
    gh: &str,
    main: &Path,
    common: &Path,
    owner: Option<u32>,
    base: &str,
    entry: Entry,
) -> Worktree {
    let name = entry
        .path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let mut worktree = Worktree {
        name,
        path: entry.path.clone(),
        branch: entry.branch.clone(),
        locked: entry.locked,
        provenance: provenance(&entry.path, common),
        state: None,
        modified: 0,
        untracked: 0,
        target_bytes: 0,
        foreign: None,
    };
    if worktree.provenance != Provenance::Ours {
        return worktree;
    }
    let scan = scan(&entry.path, owner);
    worktree.target_bytes = scan.target_bytes;
    worktree.foreign = scan.foreign;
    // A worktree git cannot read is not a reason to stop: it is reported as one that cannot be analysed.
    match status_counts(git, &entry.path) {
        Ok((modified, untracked)) => {
            worktree.modified = modified;
            worktree.untracked = untracked;
        }
        Err(message) => {
            worktree.provenance = Provenance::NotOurs(format!("git cannot read it: {message}"));
            return worktree;
        }
    }
    match state(git, gh, main, &entry.path, entry.branch.as_deref(), base) {
        Ok(state) => worktree.state = Some(state),
        Err(message) => {
            worktree.provenance = Provenance::NotOurs(format!("git cannot read it: {message}"));
        }
    }
    worktree
}

/// Whether the directory is a worktree this repository made: its `.git` is a file that names a record under the
/// repository's own `worktrees/` folder.
fn provenance(path: &Path, common: &Path) -> Provenance {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Provenance::Missing;
    };
    if !meta.is_dir() {
        return Provenance::NotOurs("not a directory".to_owned());
    }
    let dot_git = path.join(".git");
    let Ok(link) = std::fs::symlink_metadata(&dot_git) else {
        return Provenance::NotOurs("it has no .git".to_owned());
    };
    if link.is_dir() {
        return Provenance::NotOurs("independent clone".to_owned());
    }
    let Ok(text) = std::fs::read_to_string(&dot_git) else {
        return Provenance::NotOurs("its .git file cannot be read".to_owned());
    };
    let Some(target) = text.trim().strip_prefix("gitdir:") else {
        return Provenance::NotOurs("its .git file names no git directory".to_owned());
    };
    if canonical(Path::new(target.trim())).starts_with(common.join("worktrees")) {
        Provenance::Ours
    } else {
        Provenance::NotOurs("not a worktree of this repository".to_owned())
    }
}

fn status_counts(git: &Git, path: &Path) -> Result<(usize, usize), String> {
    let status = git.run(path, &["status", "--porcelain", "--untracked-files=normal"])?;
    let untracked = status.lines().filter(|l| l.starts_with("??")).count();
    let others = status.lines().filter(|l| !l.is_empty()).count();
    Ok((others - untracked, untracked))
}

fn state(
    git: &Git,
    gh: &str,
    main: &Path,
    path: &Path,
    branch: Option<&str>,
    base: &str,
) -> Result<State, String> {
    if git.succeeds(path, &["merge-base", "--is-ancestor", "HEAD", base])? {
        return Ok(State::Merged);
    }
    let cherry = git.run(path, &["cherry", base, "HEAD"])?;
    if !cherry.lines().any(|line| line.starts_with('+')) {
        return Ok(State::Applied);
    }
    let head = git.run(path, &["rev-parse", "HEAD"])?;
    if let Some(branch) = branch
        && merged_pull_request_head(gh, main, branch, &head)
    {
        return Ok(State::PullRequestMerged);
    }
    let count = git.run(path, &["rev-list", "--count", "HEAD", "--not", "--remotes"])?;
    match count.trim().parse::<usize>() {
        Ok(0) => Ok(State::Pushed),
        Ok(n) => Ok(State::LocalOnly(n)),
        Err(_) => Err(format!("git rev-list --count printed {count:?}")),
    }
}

/// Whether a merged pull request from `branch` had `head` as its last commit. Without `gh`, or when it fails, nothing is
/// proved, so the answer is no.
fn merged_pull_request_head(gh: &str, cwd: &Path, branch: &str, head: &str) -> bool {
    Command::new(gh)
        .args([
            "pr",
            "list",
            "--state",
            "merged",
            "--head",
            branch,
            "--json",
            "headRefOid",
            "--jq",
            ".[].headRefOid",
        ])
        .current_dir(cwd)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .is_some_and(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| line.trim() == head)
        })
}

/// What a walk of a worktree found.
#[derive(Debug, Default)]
pub(crate) struct Scan {
    pub(crate) target_bytes: u64,
    pub(crate) foreign: Option<PathBuf>,
}

/// Walks `path` without following links: the bytes under its `target/` folder, and the first entry owned by someone other
/// than `owner`.
pub(crate) fn scan(path: &Path, owner: Option<u32>) -> Scan {
    let mut scan = Scan::default();
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        note_owner(&mut scan, path, &meta, owner);
    }
    walk(path, false, owner, &mut scan);
    scan
}

fn walk(dir: &Path, in_target: bool, owner: Option<u32>, scan: &mut Scan) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let path = entry.path();
        note_owner(scan, &path, &meta, owner);
        let inside = in_target || entry.file_name() == "target";
        if meta.is_dir() {
            walk(&path, inside, owner, scan);
        } else if inside {
            scan.target_bytes += meta.len();
        }
    }
}

fn note_owner(scan: &mut Scan, path: &Path, meta: &Metadata, owner: Option<u32>) {
    if scan.foreign.is_none()
        && let (Some(expected), Some(actual)) = (owner, self::owner(meta))
        && expected != actual
    {
        scan.foreign = Some(path.to_path_buf());
    }
}

/// The user id that owns a file, where the platform has one.
pub(crate) fn owner(meta: &Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(meta.uid())
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}

/// Who owns a directory, as `scan` compares it.
pub(crate) fn owner_of(path: &Path) -> Option<u32> {
    std::fs::metadata(path).ok().as_ref().and_then(owner)
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Classifies one directory that git does not list, from what is on disk now.
pub(crate) fn classify_stray(dir: &Path) -> Option<Unclaimed> {
    let dot_git = dir.join(".git");
    if let Ok(meta) = std::fs::symlink_metadata(&dot_git) {
        return Some(if meta.is_dir() {
            Unclaimed::IndependentClone
        } else {
            Unclaimed::NotRegistered
        });
    }
    let target = dir.join("target");
    if !std::fs::symlink_metadata(&target).is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let tag = std::fs::read_to_string(target.join("CACHEDIR.TAG")).unwrap_or_default();
    if !tag.starts_with(CACHEDIR_SIGNATURE) {
        return Some(Unclaimed::NotCargoTarget);
    }
    let only_target = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().all(|e| e.file_name() == "target"))
        .unwrap_or(false);
    Some(if only_target {
        Unclaimed::Sweepable
    } else {
        Unclaimed::HoldsOtherFiles
    })
}

fn strays(root: &Path, claimed: &[PathBuf], owner: Option<u32>) -> Vec<Stray> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<Stray> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|entry| !claimed.contains(&canonical(&entry.path())))
        .filter_map(|entry| {
            let path = entry.path();
            let kind = classify_stray(&path)?;
            let target_bytes = scan(&path, owner).target_bytes;
            Some(Stray {
                path,
                kind,
                target_bytes,
            })
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_porcelain_listing_gives_the_main_checkout_first_then_each_branch_or_detached_head() {
        let text = "worktree /repo\nHEAD aaa\nbranch refs/heads/main\n\n\
                    worktree /repo/.opencode/worktrees/one\nHEAD bbb\nbranch refs/heads/feat/one\n\n\
                    worktree /repo/.opencode/worktrees/two\nHEAD ccc\ndetached\nlocked reason here\n\n\
                    worktree /repo/.opencode/worktrees/three\nHEAD ddd\nbranch refs/heads/three\nlocked\nprunable gitdir file points to non-existent location\n";
        let entries = parse_porcelain(text);
        assert_eq!(
            entries,
            vec![
                Entry {
                    path: PathBuf::from("/repo"),
                    branch: Some("main".to_owned()),
                    locked: false,
                },
                Entry {
                    path: PathBuf::from("/repo/.opencode/worktrees/one"),
                    branch: Some("feat/one".to_owned()),
                    locked: false,
                },
                Entry {
                    path: PathBuf::from("/repo/.opencode/worktrees/two"),
                    branch: None,
                    locked: true,
                },
                Entry {
                    path: PathBuf::from("/repo/.opencode/worktrees/three"),
                    branch: Some("three".to_owned()),
                    locked: true,
                },
            ]
        );
    }

    #[test]
    fn an_empty_listing_has_no_entries() {
        assert!(parse_porcelain("").is_empty());
    }

    #[test]
    fn only_landed_work_is_finished() {
        assert!(State::Merged.is_finished());
        assert!(State::Applied.is_finished());
        assert!(State::PullRequestMerged.is_finished());
        assert!(!State::Pushed.is_finished());
        assert!(!State::LocalOnly(1).is_finished());
    }

    #[test]
    fn a_directory_is_classified_from_what_it_holds() {
        let root = tempfile::tempdir().unwrap();
        let tag = "Signature: 8a477f597d28d172789f06886806bc55\n";
        let make = |name: &str| {
            let dir = root.path().join(name);
            std::fs::create_dir_all(dir.join("target")).unwrap();
            dir
        };

        let plain = root.path().join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        assert_eq!(classify_stray(&plain), None, "no target and no .git");

        let cargo = make("cargo");
        std::fs::write(cargo.join("target/CACHEDIR.TAG"), tag).unwrap();
        assert_eq!(classify_stray(&cargo), Some(Unclaimed::Sweepable));

        std::fs::write(cargo.join("notes.txt"), "x").unwrap();
        assert_eq!(classify_stray(&cargo), Some(Unclaimed::HoldsOtherFiles));

        assert_eq!(
            classify_stray(&make("odd")),
            Some(Unclaimed::NotCargoTarget)
        );

        let clone = make("clone");
        std::fs::create_dir(clone.join(".git")).unwrap();
        assert_eq!(classify_stray(&clone), Some(Unclaimed::IndependentClone));

        let linked = make("linked");
        std::fs::write(linked.join(".git"), "gitdir: /elsewhere\n").unwrap();
        assert_eq!(classify_stray(&linked), Some(Unclaimed::NotRegistered));
    }

    #[test]
    fn a_scan_counts_only_the_bytes_under_target_and_names_a_foreign_owner() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("target/debug")).unwrap();
        std::fs::write(root.path().join("target/debug/out"), vec![0u8; 7]).unwrap();
        std::fs::write(root.path().join("target/top"), vec![0u8; 5]).unwrap();
        std::fs::write(root.path().join("source.rs"), vec![0u8; 100]).unwrap();
        let mine = owner_of(root.path());

        let own = scan(root.path(), mine);
        assert_eq!(own.target_bytes, 12);
        assert_eq!(own.foreign, None);

        if let Some(uid) = mine {
            let other = scan(root.path(), Some(uid + 1));
            assert!(
                other.foreign.is_some(),
                "a different expected owner differs"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_owner_is_the_uid_of_the_file() {
        use std::os::unix::fs::MetadataExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        std::fs::write(&file, "x").unwrap();
        let real = std::fs::metadata(&file).unwrap().uid();
        assert_eq!(owner_of(&file), Some(real));
        assert_eq!(owner_of(&dir.path().join("missing")), None);
        // Only root may give a file away; where that works, a uid that is neither 0 nor 1 must come back as itself.
        if std::os::unix::fs::chown(&file, Some(4242), None).is_ok() {
            assert_eq!(owner_of(&file), Some(4242));
        }
    }
}
