//! Writes the render into a repository: plans every action first, refuses before writing anything when a file was edited
//! by hand, then writes each file atomically and the manifest last. Ported from `runner/src/apply.ts`.

use std::path::Path;

use crate::contract::{Contract, ContractError, ContractFile, FileClass, Mode};
use crate::guard::{Unfinished, declared_move_guard, render_delete_guard};
use crate::lock::{LockError, LockOptions, acquire_lock};
use crate::manifest::{
    MANIFEST_PATH, Manifest, ManifestEntry, ManifestError, OLD_MANIFEST_PATH, TOOL_DIR,
    read_manifest, serialise_manifest, sha256,
};
use crate::mode::{ModeSource, set_executable};
use crate::path_moves::MoveError;
use crate::paths::{PathError, find_case_collisions, resolve_inside};
use crate::render::{final_content, short_diff};

#[derive(Debug, Default)]
pub struct Options {
    pub force: bool,
    pub dry_run: bool,
    pub repair: bool,
    pub lock: LockOptions,
    pub package_version: Option<String>,
    /// The Preset files this render applies, by path, with their hashes (see `presets`). Recorded in the manifest, which keeps
    /// only the last render's: a render that applies none clears them.
    pub presets: std::collections::BTreeMap<String, String>,
    /// Existing files that differ from the render and may be overwritten on first adoption, by path. `migrate` names the YAML
    /// files that are equal to the render and differ only in their text. Any other differing file is still refused.
    pub adopt: std::collections::BTreeSet<String>,
    /// Turns a warning of the plan into a refusal, so nothing is written (`--strict`).
    pub strict: bool,
    /// Leaves a file at a retired path where it is (ADR-0074): the package's own repository (ADR-0064).
    pub keep_retired: bool,
    /// Lets the orphan deletion through on the uncommitted changes an interrupted render left (ADR-0082). Only `render` sets it.
    pub resume: bool,
    /// Replaces an unedited `SECURITY.md` that was seeded with another repository's text, and warns about an edited one (ADR-0094). Only
    /// `render` sets it, so `migrate` and `init` keep an existing seed.
    pub correct_security_text: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Create,
    Update,
    Unchanged,
    Adopt,
    Seed,
    SeedKept,
    External,
    Chmod,
    Delete,
    Forget,
    Move,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub kind: Kind,
    pub path: String,
}

impl Kind {
    /// The name the TypeScript runner prints for the action.
    pub fn name(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Unchanged => "unchanged",
            Self::Adopt => "adopt",
            Self::Seed => "seed",
            Self::SeedKept => "seed-kept",
            Self::External => "external",
            Self::Chmod => "chmod",
            Self::Delete => "delete",
            Self::Forget => "forget",
            Self::Move => "move",
        }
    }
}

impl std::fmt::Display for Action {
    /// `kind:path`, with the kind spelled as the TypeScript runner spells it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.kind.name(), self.path)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub actions: Vec<Action>,
    pub refusals: Vec<String>,
    /// Things a render did not do and the person must: a file whose index mode needs a git command (ADR-0055).
    pub warnings: Vec<String>,
    pub written: usize,
    pub deleted: usize,
    pub dry_run: bool,
}

/// Anything that stops a run before or while it writes. Refusals are not errors: they come back in the report.
#[derive(Debug)]
pub enum ApplyError {
    Path(PathError),
    Contract(ContractError),
    Lock(LockError),
    Manifest(ManifestError),
    /// A file could not be read, written or removed; `what` names it.
    Io {
        what: String,
        source: std::io::Error,
    },
    /// A retired file could not be moved.
    Move(MoveError),
}

impl std::fmt::Display for ApplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Path(e) => e.fmt(f),
            Self::Contract(e) => e.fmt(f),
            Self::Lock(e) => e.fmt(f),
            Self::Manifest(e) => e.fmt(f),
            Self::Io { what, source } => write!(f, "{what}: {source}"),
            Self::Move(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for ApplyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Path(e) => Some(e),
            Self::Contract(e) => Some(e),
            Self::Lock(e) => Some(e),
            Self::Manifest(e) => Some(e),
            Self::Io { source, .. } => Some(source),
            Self::Move(e) => Some(e),
        }
    }
}

impl From<PathError> for ApplyError {
    fn from(e: PathError) -> Self {
        Self::Path(e)
    }
}
impl From<MoveError> for ApplyError {
    fn from(e: MoveError) -> Self {
        Self::Move(e)
    }
}
impl From<ContractError> for ApplyError {
    fn from(e: ContractError) -> Self {
        Self::Contract(e)
    }
}
impl From<LockError> for ApplyError {
    fn from(e: LockError) -> Self {
        Self::Lock(e)
    }
}
impl From<ManifestError> for ApplyError {
    fn from(e: ManifestError) -> Self {
        Self::Manifest(e)
    }
}

/// Everything a run decided, before anything is written.
#[derive(Debug)]
pub struct Plan {
    pub actions: Vec<Action>,
    pub refusals: Vec<String>,
    pub warnings: Vec<String>,
    pub next: Manifest,
    pub writes: Vec<ContractFile>,
    pub chmods: Vec<ContractFile>,
    pub deletes: Vec<String>,
    /// The files to move with `git mv` before anything is written, as `(from, to)`.
    pub moves: Vec<(String, String)>,
    /// The moves an interrupted render already made, as `(from, to)` (ADR-0082).
    pub moved: Vec<(String, String)>,
}

fn io_error(what: &str, source: std::io::Error) -> ApplyError {
    ApplyError::Io {
        what: what.to_owned(),
        source,
    }
}

fn wants_exec(f: &ContractFile) -> bool {
    f.mode == Mode::Executable
}

/// A file to plan for: where the repository is and where the file sits in it.
#[derive(Clone, Copy)]
struct Place<'a> {
    root: &'a Path,
    abs: &'a Path,
    source: ModeSource,
}

/// Whether the executable mode of `f` differs from the contract, so that a chmod is due. Only the filesystem path can chmod: on the
/// index path the runner never changes the mode, so a difference is a warning ([`index_mode_warning`]) and `check` reports it.
fn mode_drift(place: Place<'_>, f: &ContractFile) -> Result<bool, ApplyError> {
    if place.source != ModeSource::Filesystem {
        return Ok(false);
    }
    let found = place
        .source
        .is_executable(place.root, &f.path, place.abs)
        .map_err(|e| io_error(&f.path, e))?;
    Ok(found.is_some_and(|exec| exec != wants_exec(f)))
}

/// What a render cannot do on the index path (ADR-0055): git holds the mode, and the runner never stages. A tracked file whose index
/// mode differs from the contract, or a file the contract wants executable that git does not track yet, gets the git command that fixes it.
fn index_mode_warning(place: Place<'_>, f: &ContractFile) -> Result<Option<String>, ApplyError> {
    if place.source != ModeSource::Index {
        return Ok(None);
    }
    let wants = wants_exec(f);
    let found = place
        .source
        .is_executable(place.root, &f.path, place.abs)
        .map_err(|e| io_error(&f.path, e))?;
    let path = &f.path;
    Ok(match found {
        Some(exec) if exec != wants => {
            let (is, sign) = if wants {
                ("not executable", "+x")
            } else {
                ("executable", "-x")
            };
            Some(format!(
                "{path}: git records it as {is}, but the render wants it {}: run `git update-index --chmod={sign} {path}`",
                if wants {
                    "executable"
                } else {
                    "not executable"
                }
            ))
        }
        None if wants => Some(format!(
            "{path}: the render wants it executable and git does not track it yet: after the render, run `git add --chmod=+x {path}`"
        )),
        _ => None,
    })
}

/// The text of a file, or `None` when it does not exist.
fn read(abs: &Path) -> Result<Option<String>, ApplyError> {
    if !abs.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(abs).map_err(|e| io_error(&abs.display().to_string(), e))?;
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

fn entry(
    f: &ContractFile,
    class: FileClass,
    hash: Option<String>,
    remove_on_detach: bool,
) -> ManifestEntry {
    ManifestEntry {
        class,
        hash,
        remove_on_detach,
        builtins: f.builtins.clone(),
    }
}

/// The content is already right: only the executable bit may still differ (set and cleared as the contract says).
fn settle(
    plan: &mut Plan,
    f: &ContractFile,
    place: Place<'_>,
    adopt: bool,
) -> Result<(), ApplyError> {
    let drift = mode_drift(place, f)?;
    if drift {
        plan.chmods.push(f.clone());
    }
    let action = |kind| Action {
        kind,
        path: f.path.clone(),
    };
    if adopt {
        plan.actions.push(action(Kind::Adopt));
    }
    if drift {
        plan.actions.push(action(Kind::Chmod));
    } else if !adopt {
        plan.actions.push(action(Kind::Unchanged));
    }
    Ok(())
}

fn action(f: &ContractFile, kind: Kind) -> Action {
    Action {
        kind,
        path: f.path.clone(),
    }
}

fn rendered_file(f: &ContractFile, content: &str) -> ContractFile {
    ContractFile {
        content: Some(content.to_owned()),
        ..f.clone()
    }
}

fn plan_seed(
    f: &ContractFile,
    content: &str,
    current: Option<String>,
    prev: Option<&ManifestEntry>,
    plan: &mut Plan,
) {
    let hash = sha256(content);
    match current {
        None => {
            plan.writes.push(rendered_file(f, content));
            plan.actions.push(action(f, Kind::Seed));
            plan.next
                .files
                .insert(f.path.clone(), entry(f, FileClass::Seed, Some(hash), false));
        }
        Some(text) => {
            plan.actions.push(action(f, Kind::SeedKept));
            let kept = prev
                .filter(|p| p.class == FileClass::Seed)
                .and_then(|p| p.hash.clone())
                .unwrap_or_else(|| sha256(&text));
            plan.next
                .files
                .insert(f.path.clone(), entry(f, FileClass::Seed, Some(kept), false));
        }
    }
}

/// Plans the one seed a render may write again (ADR-0094): the `SECURITY.md` seeded with another repository's text. Returns whether it
/// did; when it did not, the file is kept like any seed, with a warning when it still names that repository's crates.
fn plan_wrong_seed(
    f: &ContractFile,
    content: &str,
    current: &str,
    prev: Option<&ManifestEntry>,
    root: &Path,
    plan: &mut Plan,
) -> bool {
    let recorded = prev.and_then(|p| p.hash.as_deref());
    let kind = if crate::security_text::replaces(f, current, content, root) {
        plan.writes.push(rendered_file(f, content));
        Kind::Update
    } else if crate::security_text::was_replaced(f, current, content, recorded) {
        Kind::Unchanged
    } else {
        plan.warnings
            .extend(crate::security_text::warning(f, current, content, root));
        return false;
    };
    plan.actions.push(action(f, kind));
    let hash = Some(sha256(content));
    plan.next
        .files
        .insert(f.path.clone(), entry(f, FileClass::Seed, hash, false));
    true
}

fn plan_owned(
    f: &ContractFile,
    content: &str,
    current: Option<String>,
    prev: Option<&ManifestEntry>,
    opts: &Options,
    place: Place<'_>,
    plan: &mut Plan,
) -> Result<(), ApplyError> {
    let hash = sha256(content);
    plan.next.files.insert(
        f.path.clone(),
        entry(
            f,
            FileClass::Owned,
            Some(hash),
            f.remove_on_detach == Some(true),
        ),
    );
    let prev_seed_hash = prev
        .filter(|p| p.class == FileClass::Seed)
        .and_then(|p| p.hash.as_deref());
    let prev_owned_hash = prev
        .filter(|p| p.class == FileClass::Owned)
        .and_then(|p| p.hash.as_deref());
    // Before the recorded hash: a render that failed part-way wrote the file but not the manifest, so an old hash is no hand edit.
    if current.as_deref() == Some(content) {
        let adopt = prev_owned_hash.or(prev_seed_hash).is_none();
        return settle(plan, f, place, adopt);
    }
    if let (Some(text), Some(seeded)) = (&current, prev_seed_hash)
        && sha256(text) != seeded
        && !opts.force
    {
        plan.refusals.push(format!(
            "{}: was seeded and has been edited, turning it into an owned file would overwrite your edits (use --force)",
            f.path
        ));
        return Ok(());
    }
    let Some(text) = current else {
        plan.writes.push(rendered_file(f, content));
        plan.actions.push(action(f, Kind::Create));
        return Ok(());
    };
    if let Some(owned_hash) = prev_owned_hash {
        if sha256(&text) != owned_hash && !opts.force {
            plan.refusals.push(format!(
                "{}: was edited by hand since the last render (use --force to overwrite)\n{}",
                f.path,
                short_diff(&text, content, 6)
            ));
        } else {
            plan.writes.push(rendered_file(f, content));
            plan.actions.push(action(f, Kind::Update));
        }
    } else if prev_seed_hash.is_some_and(|seeded| sha256(&text) == seeded) {
        // An untouched seed becomes owned: it is still exactly what was seeded, so overwriting loses nothing.
        plan.writes.push(rendered_file(f, content));
        plan.actions.push(action(f, Kind::Update));
    } else if opts.force || opts.adopt.contains(&f.path) {
        plan.writes.push(rendered_file(f, content));
        plan.actions.push(action(f, Kind::Update));
    } else {
        plan.refusals.push(format!(
            "{}: already exists and differs from the render, so the runner will not adopt it (use --force to overwrite)\n{}",
            f.path,
            short_diff(&text, content, 6)
        ));
    }
    Ok(())
}

/// Plans every action without touching the disk. Refusals are collected so the run can stop before writing anything.
///
/// # Errors
/// Returns an error when two contract paths differ only by case, a path escapes the repository, a file cannot be read, or a file's content cannot be rendered (for example, an unknown pin).
pub fn plan(
    contract: &Contract,
    root: &Path,
    manifest: &Manifest,
    opts: &Options,
) -> Result<Plan, ApplyError> {
    let mut next = Manifest::empty();
    next.package_version = opts
        .package_version
        .clone()
        .or_else(|| manifest.package_version.clone());
    next.presets = opts.presets.clone();
    let source = ModeSource::of(root);
    let mut plan = Plan {
        actions: Vec::new(),
        refusals: Vec::new(),
        warnings: Vec::new(),
        next,
        writes: Vec::new(),
        chmods: Vec::new(),
        deletes: Vec::new(),
        moves: Vec::new(),
        moved: Vec::new(),
    };

    let paths: Vec<&str> = contract.files.iter().map(|f| f.path.as_str()).collect();
    let collisions = find_case_collisions(&paths);
    if !collisions.is_empty() {
        return Err(PathError::CaseCollisions(collisions).into());
    }

    let moving = if opts.keep_retired {
        crate::path_moves::Pending::default()
    } else {
        crate::path_moves::pending(contract, root)?
    };
    plan.refusals.extend(moving.both.iter().cloned());
    let moved = if opts.keep_retired {
        std::collections::BTreeMap::default()
    } else {
        crate::path_moves::made(contract, root, manifest)?
    };
    plan.moved = moved
        .iter()
        .map(|(to, from)| ((*from).to_owned(), (*to).to_owned()))
        .collect();

    for f in &contract.files {
        // A file about to move is judged by what is at its old path, with what the manifest recorded for it there.
        let from = moving.moves.get(f.path.as_str()).copied();
        let abs = resolve_inside(root, from.unwrap_or(&f.path))?;
        let recorded_at = from.or_else(|| moved.get(f.path.as_str()).copied());
        let prev = manifest.files.get(recorded_at.unwrap_or(&f.path));
        let current = read(&abs)?;
        if let Some(from) = from {
            plan.moves.push((from.to_owned(), f.path.clone()));
            plan.actions.push(Action {
                kind: Kind::Move,
                path: format!("{from} -> {}", f.path),
            });
        }
        if f.class == FileClass::External {
            plan.next
                .files
                .insert(f.path.clone(), entry(f, FileClass::External, None, false));
            plan.actions.push(action(f, Kind::External));
            continue;
        }
        let content = final_content(f, &contract.pins)?;
        let place = Place {
            root,
            abs: &abs,
            source,
        };
        // A moved file keeps the mode git recorded for it, so there is nothing to say until it is at its new path.
        if from.is_none() {
            plan.warnings.extend(index_mode_warning(place, f)?);
        }
        if f.class == FileClass::Seed {
            let corrected = opts.correct_security_text
                && current
                    .as_deref()
                    .is_some_and(|text| plan_wrong_seed(f, &content, text, prev, root, &mut plan));
            if !corrected {
                plan_seed(f, &content, current, prev, &mut plan);
            }
        } else {
            plan_owned(f, &content, current, prev, opts, place, &mut plan)?;
        }
    }

    plan_orphans(contract, root, manifest, opts, &moving, &mut plan)?;
    Ok(plan)
}

/// Orphans: owned files the contract no longer lists. Seed and external files are never deleted, only dropped from the
/// manifest.
fn plan_orphans(
    contract: &Contract,
    root: &Path,
    manifest: &Manifest,
    opts: &Options,
    moving: &crate::path_moves::Pending<'_>,
    plan: &mut Plan,
) -> Result<(), ApplyError> {
    for (path, e) in &manifest.files {
        // A moved file, or one that both paths hold, is not an orphan to delete.
        if moving.retired.contains(path.as_str())
            || plan.moved.iter().any(|(from, _)| from == path)
            || e.class != FileClass::Owned
            || contract.files.iter().any(|f| f.path == *path)
        {
            continue;
        }
        // On a case-insensitive filesystem the old and the new name are one file, and deleting the orphan would delete
        // the render.
        if let Some(renamed) = contract
            .files
            .iter()
            .find(|f| f.path.to_lowercase() == path.to_lowercase())
        {
            plan.refusals.push(format!(
                "{path} and {} differ only by case, which is one file on a case-insensitive filesystem. Rename it by hand and render again",
                renamed.path
            ));
            continue;
        }
        match read(&resolve_inside(root, path)?)? {
            None => plan.actions.push(Action { kind: Kind::Forget, path: path.clone() }),
            // A file a recipe moved is kept when it was edited: the merged file renders beside it, and `moved::warnings` says so.
            Some(text) if e.hash.as_deref().is_some_and(|h| sha256(&text) != h) && !opts.force && crate::moved::replacement(contract, path).is_some() => {
                plan.actions.push(Action { kind: Kind::Forget, path: path.clone() });
            }
            Some(text) if e.hash.as_deref().is_some_and(|h| sha256(&text) != h) && !opts.force => plan.refusals.push(format!(
                "{path}: no longer rendered, but it was edited by hand since the last render, so it is not deleted (use --force)"
            )),
            Some(_) => {
                plan.deletes.push(path.clone());
                plan.actions.push(Action { kind: Kind::Delete, path: path.clone() });
            }
        }
    }
    Ok(())
}

/// Atomic write: the file is written inside the tool folder, on the same filesystem, then renamed into place.
fn write_atomic(root: &Path, f: &ContractFile) -> Result<(), ApplyError> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let abs = resolve_inside(root, &f.path)?;
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent).map_err(|e| io_error(&f.path, e))?;
    }
    let stage = root.join(TOOL_DIR).join("stage");
    std::fs::create_dir_all(&stage).map_err(|e| io_error(".pkl-gen/stage", e))?;
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = stage.join(format!("{}-{unique}", std::process::id()));
    std::fs::write(&tmp, f.content.as_deref().unwrap_or("")).map_err(|e| io_error(&f.path, e))?;
    set_executable(&tmp, wants_exec(f)).map_err(|e| io_error(&f.path, e))?;
    std::fs::rename(&tmp, &abs).map_err(|e| io_error(&f.path, e))
}

/// Applies the contract to the files under `root`, taking the write lock unless `opts.dry_run`, and writes the manifest.
///
/// # Errors
/// Returns an error when `root` is not a directory, the lock cannot be acquired, the manifest cannot be read or written, planning fails, or a file cannot be written, chmodded, or deleted.
pub fn apply(contract: &Contract, root: &Path, opts: &Options) -> Result<Report, ApplyError> {
    if !root.is_dir() {
        return Err(PathError::NotADirectory {
            root: root.to_owned(),
        }
        .into());
    }
    // The lock is released when `_lock` goes out of scope, on success and on error alike.
    let _lock = if opts.dry_run {
        None
    } else {
        Some(acquire_lock(root, &opts.lock)?)
    };
    run(contract, root, opts)
}

/// Writes `.scaffold/manifest.json` and removes `.pkl-gen/manifest.json` afterwards, so a repository ends with one manifest;
/// the old one is removed only once the new one is written.
fn write_manifest(
    root: &Path,
    manifest: &Manifest,
    only_if_changed: bool,
) -> Result<(), ApplyError> {
    let name = MANIFEST_PATH;
    let path = root.join(name);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| io_error(name, e))?;
    }
    let text = serialise_manifest(manifest);
    let unchanged =
        only_if_changed && std::fs::read_to_string(&path).is_ok_and(|existing| existing == text);
    if !unchanged {
        crate::atomic::write(&path, text).map_err(|e| io_error(name, e))?;
    }
    let old = root.join(OLD_MANIFEST_PATH);
    if old.exists() {
        std::fs::remove_file(&old).map_err(|e| io_error(OLD_MANIFEST_PATH, e))?;
    }
    Ok(())
}

/// What an interrupted render may already have done of this plan: the files that need no write and no chmod, the orphans that are
/// gone and the moves that were made.
fn unfinished<'a>(
    contract: &'a Contract,
    root: &Path,
    actions: &'a [Action],
    moved: &'a [(String, String)],
) -> Unfinished<'a> {
    let of = |kinds: &'static [Kind]| {
        actions
            .iter()
            .filter(|a| kinds.contains(&a.kind))
            .map(|a| a.path.as_str())
    };
    let mut rendered: std::collections::BTreeSet<_> = of(&[Kind::Unchanged, Kind::Adopt]).collect();
    for path in of(&[Kind::Chmod]) {
        rendered.remove(path);
    }
    Unfinished {
        rendered,
        deleted: of(&[Kind::Forget])
            .filter(|path| root.join(path).symlink_metadata().is_err())
            .collect(),
        moved: moved
            .iter()
            .map(|(from, to)| (to.as_str(), from.as_str()))
            .collect(),
        repointed: crate::path_moves::importers(contract).collect(),
    }
}

fn run(contract: &Contract, root: &Path, opts: &Options) -> Result<Report, ApplyError> {
    if opts.repair {
        return repair(contract, root, opts);
    }
    let manifest = read_manifest(root)?;
    let Plan {
        actions,
        mut refusals,
        warnings,
        next,
        writes,
        chmods,
        deletes,
        moves,
        moved,
    } = plan(contract, root, &manifest, opts)?;
    // The delete guard runs once, here, before anything is written. --force does not override it.
    if !deletes.is_empty() {
        let paths: Vec<&str> = deletes.iter().map(String::as_str).collect();
        let unfinished = if opts.resume {
            unfinished(contract, root, &actions, &moved)
        } else {
            Unfinished::default()
        };
        refusals.extend(render_delete_guard(root, &paths, unfinished));
    }
    if !moves.is_empty() {
        let paths: Vec<&str> = moves.iter().map(|(from, _)| from.as_str()).collect();
        refusals.extend(declared_move_guard(root, &paths));
    }
    if opts.strict {
        refusals.extend(warnings.iter().map(|w| format!("{w} (--strict)")));
    }
    if !refusals.is_empty() || opts.dry_run {
        return Ok(Report {
            actions,
            refusals,
            warnings,
            written: 0,
            deleted: 0,
            dry_run: opts.dry_run,
        });
    }

    // An interrupted render may have made a move and not pointed the imports at it yet. Doing it again changes nothing.
    for (from, to) in &moved {
        crate::path_moves::repoint(contract, root, from, to)?;
    }
    for (from, to) in &moves {
        crate::path_moves::git_move(root, from, to)?;
        crate::path_moves::repoint(contract, root, from, to)?;
    }
    for f in &writes {
        write_atomic(root, f)?;
    }
    for f in &chmods {
        let abs = resolve_inside(root, &f.path)?;
        set_executable(&abs, wants_exec(f)).map_err(|e| io_error(&f.path, e))?;
    }
    for path in &deletes {
        std::fs::remove_file(resolve_inside(root, path)?).map_err(|e| io_error(path, e))?;
    }
    let stage = root.join(TOOL_DIR).join("stage");
    if stage.exists() {
        std::fs::remove_dir_all(&stage).map_err(|e| io_error(".pkl-gen/stage", e))?;
    }
    write_manifest(root, &next, true)?;
    Ok(Report {
        actions,
        refusals,
        warnings,
        written: writes.len(),
        deleted: deletes.len(),
        dry_run: false,
    })
}

/// Rebuilds the manifest from a clean render. Files that differ from the render are left out, never adopted.
fn repair(contract: &Contract, root: &Path, opts: &Options) -> Result<Report, ApplyError> {
    let mut next = Manifest::empty();
    next.package_version = opts.package_version.clone();
    next.presets = opts.presets.clone();
    let mut refusals = Vec::new();
    for f in &contract.files {
        let current = read(&resolve_inside(root, &f.path)?)?;
        if f.class == FileClass::External {
            next.files
                .insert(f.path.clone(), entry(f, FileClass::External, None, false));
            continue;
        }
        let content = final_content(f, &contract.pins)?;
        if current.as_deref() == Some(content.as_str()) {
            next.files.insert(
                f.path.clone(),
                entry(
                    f,
                    f.class,
                    Some(sha256(&content)),
                    f.remove_on_detach == Some(true),
                ),
            );
        } else {
            let why = if current.is_none() {
                "missing"
            } else {
                "differs from the render"
            };
            refusals.push(format!(
                "{}: {why}, left out of the repaired manifest",
                f.path
            ));
        }
    }
    if !opts.dry_run {
        write_manifest(root, &next, false)?;
    }
    Ok(Report {
        actions: Vec::new(),
        refusals,
        warnings: Vec::new(),
        written: 0,
        deleted: 0,
        dry_run: opts.dry_run,
    })
}

#[cfg(test)]
mod tests {
    use crate::workflow_path;

    use super::*;
    use crate::contract::Mode;
    use crate::manifest::{ManifestEntry, read_manifest, sha256};
    use crate::testutil::{
        commit_all, contract_of, external, get, git, git_repo, has, mode_of, owned, put, seed,
        set_mode,
    };

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn run(c: &Contract, root: &Path) -> Report {
        apply(c, root, &Options::default()).unwrap()
    }

    fn run_with(c: &Contract, root: &Path, opts: Options) -> Report {
        apply(c, root, &opts).unwrap()
    }

    fn fails(c: &Contract, root: &Path, opts: &Options) -> String {
        apply(c, root, opts).unwrap_err().to_string()
    }

    fn kinds(r: &Report) -> Vec<String> {
        r.actions.iter().map(ToString::to_string).collect()
    }

    fn refusals(r: &Report) -> String {
        r.refusals.join("\n")
    }

    fn file(path: &str, content: &str) -> ContractFile {
        owned(path, content, Mode::Regular)
    }

    fn one(path: &str, content: &str) -> Contract {
        contract_of(vec![file(path, content)])
    }

    fn force() -> Options {
        Options {
            force: true,
            ..Options::default()
        }
    }

    fn dry() -> Options {
        Options {
            dry_run: true,
            ..Options::default()
        }
    }

    fn entry(root: &Path, path: &str) -> ManifestEntry {
        read_manifest(root).unwrap().files[path].clone()
    }

    fn manifest_paths(root: &Path) -> Vec<String> {
        read_manifest(root).unwrap().files.into_keys().collect()
    }

    const SHA: &str = "3d3c42e5aac5ba805825da76410c181273ba90b1";

    #[test]
    fn a_fresh_run_creates_owned_files_with_the_contract_mode_and_writes_the_manifest_last() {
        let dir = tmp();
        let c = contract_of(vec![
            file("a.txt", "one\n"),
            owned("s/run.sh", "#!/bin/sh\n", Mode::Executable),
        ]);
        let r = run(&c, dir.path());
        assert_eq!(kinds(&r), ["create:a.txt", "create:s/run.sh"]);
        assert_eq!(get(dir.path(), "a.txt"), "one\n");
        assert_eq!(mode_of(dir.path(), "s/run.sh"), "0755");
        assert_eq!(mode_of(dir.path(), "a.txt"), "0644");
        assert_eq!(
            entry(dir.path(), "a.txt"),
            ManifestEntry {
                class: FileClass::Owned,
                hash: Some(sha256("one\n")),
                remove_on_detach: false,
                builtins: Vec::new(),
            }
        );
        assert_eq!(r.written, 2);
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        run(&c, dir.path());
        let before = get(dir.path(), ".scaffold/manifest.json");
        let r = run(&c, dir.path());
        assert_eq!(kinds(&r), ["unchanged:a.txt"]);
        assert_eq!(r.written, 0);
        assert_eq!(get(dir.path(), ".scaffold/manifest.json"), before);
    }

    #[test]
    fn a_consumer_render_writes_the_new_manifest_and_removes_the_old_one() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        run(&c, dir.path());
        let text = get(dir.path(), ".scaffold/manifest.json");
        std::fs::remove_file(dir.path().join(".scaffold/manifest.json")).unwrap();
        put(dir.path(), ".pkl-gen/manifest.json", &text);
        let r = run(&c, dir.path());
        assert_eq!(kinds(&r), ["unchanged:a.txt"], "the old manifest is read");
        assert_eq!(get(dir.path(), ".scaffold/manifest.json"), text);
        assert!(!has(dir.path(), ".pkl-gen/manifest.json"));
    }

    #[test]
    fn both_manifests_stop_the_render_naming_both() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        run(&c, dir.path());
        put(
            dir.path(),
            ".pkl-gen/manifest.json",
            &get(dir.path(), ".scaffold/manifest.json"),
        );
        assert!(fails(&c, dir.path(), &Options::default()).contains("are both manifests"));
    }

    #[test]
    fn no_stage_files_are_left_behind() {
        let dir = tmp();
        run(&one("a.txt", "x\n"), dir.path());
        assert!(!has(dir.path(), ".pkl-gen/stage"));
        let names = |folder: &str| -> Vec<_> {
            std::fs::read_dir(dir.path().join(folder))
                .map(|entries| entries.map(|e| e.unwrap().file_name()).collect())
                .unwrap_or_default()
        };
        assert_eq!(names(".scaffold"), ["manifest.json"]);
        assert!(names(".pkl-gen").is_empty());
    }

    #[test]
    fn an_unmodified_owned_file_is_updated_when_the_render_changes() {
        let dir = tmp();
        run(&one("a.txt", "one\n"), dir.path());
        let r = run(&one("a.txt", "two\n"), dir.path());
        assert_eq!(kinds(&r), ["update:a.txt"]);
        assert_eq!(get(dir.path(), "a.txt"), "two\n");
    }

    #[test]
    fn a_hand_edited_owned_file_is_refused_and_nothing_else_is_written() {
        let dir = tmp();
        run(
            &contract_of(vec![file("a.txt", "one\n"), file("b.txt", "b1\n")]),
            dir.path(),
        );
        put(dir.path(), "a.txt", "edited\n");
        let r = run(
            &contract_of(vec![file("a.txt", "one\n"), file("b.txt", "b2\n")]),
            dir.path(),
        );
        assert_eq!(r.refusals.len(), 1);
        assert!(r.refusals[0].contains("a.txt: was edited by hand"));
        assert!(r.refusals[0].contains("line 1 on disk:  edited"));
        assert_eq!(r.written, 0);
        assert_eq!(get(dir.path(), "a.txt"), "edited\n");
        assert_eq!(get(dir.path(), "b.txt"), "b1\n");
    }

    #[test]
    fn the_refusal_for_a_hand_edit_has_the_exact_text() {
        let dir = tmp();
        run(&one("a.txt", "one\n"), dir.path());
        put(dir.path(), "a.txt", "edited\n");
        let r = run(&one("a.txt", "one\n"), dir.path());
        assert_eq!(
            r.refusals,
            [
                "a.txt: was edited by hand since the last render (use --force to overwrite)\n    line 1 on disk:  edited\n    line 1 rendered: one"
            ]
        );
    }

    /// `a.txt` and `dir/b.txt` rendered, then a render of their next content that wrote `a.txt` and failed on `dir/b.txt`, and
    /// the cause of the failure cleared. A file where `dir` belongs stops the write for root too, which a mode does not.
    fn interrupted_render() -> (tempfile::TempDir, Contract) {
        let dir = tmp();
        let root = dir.path();
        let both = |a: &str, b: &str| contract_of(vec![file("a.txt", a), file("dir/b.txt", b)]);
        run(&both("a1\n", "b1\n"), root);
        let next = both("a2\n", "b2\n");
        std::fs::rename(root.join("dir"), root.join("aside")).unwrap();
        put(root, "dir", "in the way\n");
        assert!(fails(&next, root, &Options::default()).starts_with("dir/b.txt: "));
        std::fs::remove_file(root.join("dir")).unwrap();
        std::fs::rename(root.join("aside"), root.join("dir")).unwrap();
        assert_eq!(get(root, "a.txt"), "a2\n", "the first write landed");
        assert_eq!(get(root, "dir/b.txt"), "b1\n", "the second did not");
        assert_eq!(entry(root, "a.txt").hash, Some(sha256("a1\n")));
        (dir, next)
    }

    #[test]
    fn a_render_after_one_that_failed_part_way_finishes_the_work_without_force() {
        let (dir, next) = interrupted_render();
        let r = run(&next, dir.path());
        assert_eq!(r.refusals, Vec::<String>::new());
        assert_eq!(kinds(&r), ["unchanged:a.txt", "update:dir/b.txt"]);
        assert_eq!(get(dir.path(), "dir/b.txt"), "b2\n");
        assert_eq!(entry(dir.path(), "a.txt").hash, Some(sha256("a2\n")));
        assert_eq!(entry(dir.path(), "dir/b.txt").hash, Some(sha256("b2\n")));
        assert!(
            crate::check::check(&next, dir.path())
                .unwrap()
                .drift
                .is_empty()
        );
    }

    #[test]
    fn a_hand_edit_after_a_render_that_failed_part_way_is_still_refused_with_nothing_written() {
        let (dir, next) = interrupted_render();
        put(dir.path(), "a.txt", "mine\n");
        let r = run(&next, dir.path());
        assert_eq!(r.refusals.len(), 1);
        assert!(r.refusals[0].starts_with("a.txt: was edited by hand"));
        assert_eq!(r.written, 0);
        assert_eq!(get(dir.path(), "a.txt"), "mine\n");
        assert_eq!(get(dir.path(), "dir/b.txt"), "b1\n");
        assert_eq!(entry(dir.path(), "a.txt").hash, Some(sha256("a1\n")));
    }

    /// What `render` passes: an interrupted render may be finished (ADR-0082).
    fn resume() -> Options {
        Options {
            resume: true,
            ..Options::default()
        }
    }

    /// A committed repository and the next contract for it, which moves five files, writes three, sets a mode and deletes two.
    fn moves_writes_and_deletes() -> (crate::testutil::Repo, Contract) {
        let repo = git_repo(&[("README.md", "r\n")]);
        let before = contract_of(vec![
            file("a.toml", "a1\n"),
            file("same.toml", "same\n"),
            seed("s.json", "{}\n"),
            file("one.pkl", "one\n"),
            file("two.pkl", "two\n"),
            seed("hk.pkl", "seeded\n"),
            file("keep.txt", "k1\n"),
            file("run.sh", "#!/bin/sh\n"),
            file("gone1.txt", "g1\n"),
            file("gone2.txt", "g2\n"),
        ]);
        run(&before, &repo.root);
        put(&repo.root, "s.json", "{\"mine\":1}\n");
        put(&repo.root, "hk.pkl", HOOKS);
        commit_all(&repo.root, "before");
        let mut next = contract_of(vec![
            file("m1/a.toml", "a2\n"),
            file("m1/same.toml", "same\n"),
            seed("m2/s.json", "{}\n"),
            file("m1/one.pkl", "one\n"),
            file("m2/two.pkl", "two\n"),
            seed("hk.pkl", "seeded\n"),
            file("keep.txt", "k2\n"),
            file("new/c.txt", "c\n"),
            owned("run.sh", "#!/bin/sh\n", Mode::Executable),
        ]);
        let moved = |from: &str, to: &str| crate::contract::FileMove {
            from: from.into(),
            to: to.into(),
            since: "0.11.0".into(),
            reason: "r".into(),
            manual: None,
        };
        next.moves = Some(vec![
            moved("a.toml", "m1/a.toml"),
            moved("same.toml", "m1/same.toml"),
            moved("s.json", "m2/s.json"),
            moved("one.pkl", "m1/one.pkl"),
            moved("two.pkl", "m2/two.pkl"),
        ]);
        (repo, next)
    }

    /// A seeded pkl file the owner has edited, which imports two modules that move.
    const HOOKS: &str = "import \"one.pkl\" as one\nimport \"two.pkl\"\nlocal mine = 1\n";

    /// Does the first `steps` changes of a render, in the order [`super::run`] does them, and stops as a killed runner would: no
    /// manifest. Returns how many changes the whole render has. What an earlier render left to do for its moves comes first and
    /// is not counted.
    fn stop_after(c: &Contract, root: &Path, steps: usize) -> usize {
        let plan = plan(c, root, &read_manifest(root).unwrap(), &resume()).unwrap();
        assert_eq!(plan.refusals, Vec::<String>::new());
        let mut changes: Vec<Box<dyn Fn() + '_>> = Vec::new();
        for (from, to) in &plan.moved {
            crate::path_moves::repoint(c, root, from, to).unwrap();
        }
        for (from, to) in &plan.moves {
            changes.push(Box::new(move || {
                crate::path_moves::git_move(root, from, to).unwrap();
            }));
            changes.push(Box::new(move || {
                crate::path_moves::repoint(c, root, from, to).unwrap();
            }));
        }
        for f in &plan.writes {
            changes.push(Box::new(move || write_atomic(root, f).unwrap()));
        }
        for f in &plan.chmods {
            changes.push(Box::new(move || {
                set_executable(&root.join(&f.path), wants_exec(f)).unwrap();
            }));
        }
        for path in &plan.deletes {
            changes.push(Box::new(move || {
                std::fs::remove_file(root.join(path)).unwrap();
            }));
        }
        changes.iter().take(steps).for_each(|change| change());
        changes.len()
    }

    /// What a render leaves for the commit that follows it.
    fn outcome(root: &Path) -> (String, String, String) {
        (
            git(root, &["status", "--porcelain", "-uall"]),
            git(root, &["diff", "HEAD"]),
            get(root, ".scaffold/manifest.json"),
        )
    }

    #[test]
    fn a_render_stopped_after_any_change_is_finished_by_the_next_as_if_it_had_not_stopped() {
        let (repo, next) = moves_writes_and_deletes();
        assert_eq!(
            run_with(&next, &repo.root, resume()).refusals,
            Vec::<String>::new()
        );
        let whole = outcome(&repo.root);
        assert_eq!(get(&repo.root, "m2/s.json"), "{\"mine\":1}\n");
        assert_eq!(get(&repo.root, "hk.pkl"), REPOINTED);

        let mut steps = 0;
        loop {
            let (repo, next) = moves_writes_and_deletes();
            let all = stop_after(&next, &repo.root, steps);
            let planned = run_with(
                &next,
                &repo.root,
                Options {
                    dry_run: true,
                    ..resume()
                },
            );
            let done = run_with(&next, &repo.root, resume());
            assert_eq!(done.refusals, Vec::<String>::new(), "after {steps}");
            assert_eq!(planned.refusals, done.refusals, "after {steps}");
            assert_eq!(planned.actions, done.actions, "after {steps}");
            assert_eq!(outcome(&repo.root), whole, "after {steps}");
            let checked = crate::check::check(&next, &repo.root).unwrap();
            assert!(checked.drift.is_empty(), "after {steps}");
            if steps == all {
                break;
            }
            steps += 1;
        }
        assert_eq!(
            steps, 16,
            "five moves with their imports, three writes, a mode, two deletes"
        );
    }

    #[test]
    fn a_render_stopped_again_and_again_is_still_finished_as_if_it_had_not_stopped() {
        let (repo, next) = moves_writes_and_deletes();
        run_with(&next, &repo.root, resume());
        let whole = outcome(&repo.root);
        let (repo, next) = moves_writes_and_deletes();
        let (mut stops, mut left) = (0, usize::MAX);
        loop {
            let changes = stop_after(&next, &repo.root, 1);
            if changes == 0 {
                break;
            }
            // A stop that leaves no fewer changes would loop for ever.
            assert!(
                changes < left,
                "after {stops}: {changes} changes left, was {left}"
            );
            left = changes;
            stops += 1;
            let dry_run = true;
            let planned = run_with(
                &next,
                &repo.root,
                Options {
                    dry_run,
                    ..resume()
                },
            );
            assert_eq!(planned.refusals, Vec::<String>::new(), "after {stops}");
        }
        assert!(stops > 10, "{stops}");
        assert_eq!(
            run_with(&next, &repo.root, resume()).refusals,
            Vec::<String>::new()
        );
        assert_eq!(outcome(&repo.root), whole);
    }

    #[test]
    fn a_failed_write_does_not_stop_the_next_render_from_deleting_an_orphan() {
        let (repo, next) = moves_writes_and_deletes();
        put(&repo.root, "new", "in the way\n");
        assert!(fails(&next, &repo.root, &resume()).starts_with("new/c.txt: "));
        assert!(has(&repo.root, "gone1.txt"), "the deletes come last");
        std::fs::remove_file(repo.root.join("new")).unwrap();
        let r = run_with(&next, &repo.root, resume());
        assert_eq!(r.refusals, Vec::<String>::new());
        assert_eq!((r.written, r.deleted), (1, 2));
        assert!(!has(&repo.root, "gone1.txt") && !has(&repo.root, "gone2.txt"));
    }

    #[test]
    fn a_failed_move_does_not_stop_the_next_render_from_making_the_rest() {
        let (repo, next) = moves_writes_and_deletes();
        put(&repo.root, "m2", "in the way\n");
        assert!(fails(&next, &repo.root, &resume()).starts_with("m2/s.json: "));
        assert!(has(&repo.root, "m1/a.toml") && has(&repo.root, "s.json"));
        std::fs::remove_file(repo.root.join("m2")).unwrap();
        let r = run_with(&next, &repo.root, resume());
        assert_eq!(r.refusals, Vec::<String>::new());
        assert_eq!(get(&repo.root, "m1/a.toml"), "a2\n");
        assert_eq!(get(&repo.root, "m2/s.json"), "{\"mine\":1}\n");
        assert_eq!(
            entry(&repo.root, "m2/s.json").hash,
            Some(sha256("{}\n")),
            "the seed keeps the hash it was seeded with"
        );
    }

    /// [`HOOKS`] after both moves.
    const REPOINTED: &str = "import \"m1/one.pkl\" as one\nimport \"m2/two.pkl\"\nlocal mine = 1\n";

    /// Stops a render after its moves and writes, lets `edit` change the repository, and returns what the next render refuses.
    fn refused_after(edit: impl Fn(&Path), opts: Options) -> String {
        let (repo, next) = moves_writes_and_deletes();
        stop_after(&next, &repo.root, 13);
        edit(&repo.root);
        let status = || git(&repo.root, &["status", "--porcelain", "-uall"]);
        let before = (status(), get(&repo.root, ".scaffold/manifest.json"));
        let r = run_with(&next, &repo.root, opts);
        assert_eq!((r.written, r.deleted), (0, 0));
        let after = (status(), get(&repo.root, ".scaffold/manifest.json"));
        assert_eq!(after, before, "a refusal changes nothing");
        assert!(has(&repo.root, "gone1.txt"));
        refusals(&r)
    }

    #[test]
    fn a_change_the_interrupted_render_did_not_make_still_refuses_and_is_the_only_one_named() {
        let dirty = |lines: &str| {
            format!("the tracked tree is not clean, commit or stash first:\n    {lines}")
        };
        assert_eq!(
            refused_after(|root| put(root, "README.md", "mine\n"), resume()),
            dirty(" M README.md")
        );
        assert_eq!(
            refused_after(|root| put(root, "m2/s.json", "{\"mine\":2}\n"), resume()),
            dirty("RM s.json -> m2/s.json"),
            "a moved seed edited since"
        );
        assert_eq!(
            refused_after(
                |root| {
                    put(root, "keep.txt", "staged\n");
                    git(root, &["add", "keep.txt"]);
                    put(root, "keep.txt", "k2\n");
                },
                resume()
            ),
            dirty("MM keep.txt"),
            "staged content the disk does not hold"
        );
        let edited = |path: &'static str| move |root: &Path| put(root, path, "mine\n");
        for path in ["keep.txt", "m1/a.toml"] {
            assert!(
                refused_after(edited(path), resume())
                    .starts_with(&format!("{path}: was edited by hand")),
                "{path}"
            );
        }
        assert!(refused_after(edited("gone1.txt"), resume()).contains("gone1.txt: no longer"));
        assert_eq!(
            refused_after(
                edited("gone1.txt"),
                Options {
                    force: true,
                    ..resume()
                }
            ),
            dirty(" M gone1.txt"),
            "--force does not override the guard"
        );
    }

    #[test]
    fn an_owners_edit_in_a_seed_whose_imports_were_rewritten_still_refuses() {
        let dirty = |state: &str| {
            format!("the tracked tree is not clean, commit or stash first:\n    {state} hk.pkl")
        };
        let edited = REPOINTED.replace("= 1", "= 2");
        assert_eq!(
            refused_after(|root| put(root, "hk.pkl", &edited), resume()),
            dirty(" M")
        );
        let staged_edit = |root: &Path| {
            put(root, "hk.pkl", &edited);
            git(root, &["add", "hk.pkl"]);
        };
        assert_eq!(refused_after(staged_edit, resume()), dirty("M "));
        assert_eq!(
            refused_after(
                |root| {
                    staged_edit(root);
                    put(root, "hk.pkl", REPOINTED);
                },
                resume()
            ),
            dirty("MM"),
            "the staged edit would be out of sight"
        );
    }

    #[test]
    fn rewritten_imports_that_were_staged_since_do_not_stop_the_next_render() {
        let (repo, next) = moves_writes_and_deletes();
        stop_after(&next, &repo.root, 13);
        git(&repo.root, &["add", "hk.pkl"]);
        let r = run_with(&next, &repo.root, resume());
        assert_eq!(r.refusals, Vec::<String>::new());
        assert_eq!(get(&repo.root, "hk.pkl"), REPOINTED);
    }

    #[test]
    fn only_a_render_may_finish_an_interrupted_one() {
        let text = refused_after(|_| (), Options::default());
        for line in [
            " M keep.txt",
            " M hk.pkl",
            "RM a.toml -> m1/a.toml",
            "R  s.json",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
    }

    #[test]
    fn a_hand_edit_at_the_new_path_of_a_moved_file_not_yet_written_is_refused() {
        let (repo, next) = moves_writes_and_deletes();
        stop_after(&next, &repo.root, 10);
        put(&repo.root, "m1/a.toml", "mine\n");
        let r = run_with(&next, &repo.root, resume());
        assert!(
            r.refusals[0].starts_with("m1/a.toml: was edited by hand"),
            "{r:?}"
        );
        assert_eq!(get(&repo.root, "m1/a.toml"), "mine\n");
    }

    #[test]
    fn an_owned_file_that_already_equals_the_new_render_still_gets_the_contract_mode() {
        let dir = tmp();
        run(&one("run.sh", "one\n"), dir.path());
        put(dir.path(), "run.sh", "two\n");
        let next = contract_of(vec![owned("run.sh", "two\n", Mode::Executable)]);
        let r = run(&next, dir.path());
        assert_eq!(kinds(&r), ["chmod:run.sh"]);
        assert_eq!(mode_of(dir.path(), "run.sh"), "0755");
        assert_eq!(entry(dir.path(), "run.sh").hash, Some(sha256("two\n")));
    }

    #[test]
    fn a_seed_that_already_equals_the_render_becomes_owned_without_force() {
        let dir = tmp();
        run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        put(dir.path(), "README.md", "# second\n");
        let r = run(&one("README.md", "# second\n"), dir.path());
        assert_eq!(r.refusals, Vec::<String>::new());
        assert_eq!(kinds(&r), ["unchanged:README.md"]);
        let recorded = entry(dir.path(), "README.md");
        assert_eq!(recorded.class, FileClass::Owned);
        assert_eq!(recorded.hash, Some(sha256("# second\n")));
    }

    #[test]
    fn force_overwrites_a_hand_edited_owned_file() {
        let dir = tmp();
        run(&one("a.txt", "one\n"), dir.path());
        put(dir.path(), "a.txt", "edited\n");
        let r = run_with(&one("a.txt", "one\n"), dir.path(), force());
        assert!(r.refusals.is_empty());
        assert_eq!(get(dir.path(), "a.txt"), "one\n");
    }

    #[test]
    fn first_adoption_an_identical_existing_file_is_adopted_not_rewritten() {
        let dir = tmp();
        put(dir.path(), "a.txt", "same\n");
        let r = run(&one("a.txt", "same\n"), dir.path());
        assert_eq!(kinds(&r), ["adopt:a.txt"]);
        assert_eq!(r.written, 0);
        assert_eq!(entry(dir.path(), "a.txt").hash, Some(sha256("same\n")));
    }

    #[test]
    fn first_adoption_a_differing_existing_file_is_refused_with_a_diff() {
        let dir = tmp();
        put(dir.path(), "a.txt", "mine\n");
        let r = run(&one("a.txt", "theirs\n"), dir.path());
        assert_eq!(
            r.refusals,
            [
                "a.txt: already exists and differs from the render, so the runner will not adopt it (use --force to overwrite)\n    line 1 on disk:  mine\n    line 1 rendered: theirs"
            ]
        );
        assert_eq!(get(dir.path(), "a.txt"), "mine\n");
        assert!(!has(dir.path(), ".pkl-gen/manifest.json"));
    }

    #[test]
    fn first_adoption_force_overwrites_a_differing_existing_file() {
        let dir = tmp();
        put(dir.path(), "a.txt", "mine\n");
        let r = run_with(&one("a.txt", "theirs\n"), dir.path(), force());
        assert_eq!(kinds(&r), ["update:a.txt"]);
        assert_eq!(get(dir.path(), "a.txt"), "theirs\n");
    }

    #[test]
    fn first_adoption_overwrites_a_differing_file_only_when_it_is_named_in_adopt() {
        let dir = tmp();
        put(dir.path(), "a.txt", "mine\n");
        put(dir.path(), "b.txt", "mine\n");
        let contract = contract_of(vec![file("a.txt", "theirs\n"), file("b.txt", "theirs\n")]);
        let named = Options {
            adopt: ["a.txt".to_owned()].into(),
            ..Options::default()
        };
        let r = run_with(&contract, dir.path(), named);
        assert_eq!(r.refusals.len(), 1, "{:?}", r.refusals);
        assert!(r.refusals[0].starts_with("b.txt: already exists and differs"));
        assert_eq!(
            get(dir.path(), "a.txt"),
            "mine\n",
            "a refusal writes nothing"
        );
        let both = Options {
            adopt: ["a.txt".to_owned(), "b.txt".to_owned()].into(),
            ..Options::default()
        };
        let r = run_with(&contract, dir.path(), both);
        assert!(r.refusals.is_empty());
        assert_eq!(kinds(&r), ["update:a.txt", "update:b.txt"]);
        assert_eq!(get(dir.path(), "a.txt"), "theirs\n");
    }

    #[test]
    fn seed_is_written_once_then_left_alone_even_when_the_render_changes() {
        let dir = tmp();
        let first = run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        assert_eq!(kinds(&first), ["seed:README.md"]);
        put(dir.path(), "README.md", "# mine\n");
        let r = run(
            &contract_of(vec![seed("README.md", "# second\n")]),
            dir.path(),
        );
        assert_eq!(kinds(&r), ["seed-kept:README.md"]);
        assert_eq!(get(dir.path(), "README.md"), "# mine\n");
    }

    const NEW_POLICY: &str = "# Security Policy\n\n- The source code of this repository.\n";
    const OLD_POLICY: &str = crate::security_text::OLD_TEXT;

    /// What `render` passes for the seeded policy (ADR-0094).
    fn correcting() -> Options {
        Options {
            correct_security_text: true,
            resume: true,
            ..Options::default()
        }
    }

    /// A repository whose policy was seeded with the old text, and the contract that now renders another.
    fn seeded_with_the_old_policy() -> (tempfile::TempDir, Contract) {
        let dir = tmp();
        run(
            &contract_of(vec![seed("SECURITY.md", OLD_POLICY)]),
            dir.path(),
        );
        (dir, contract_of(vec![seed("SECURITY.md", NEW_POLICY)]))
    }

    #[test]
    fn a_render_replaces_an_unedited_wrong_policy_once_and_strict_does_not_refuse_it() {
        let (dir, next) = seeded_with_the_old_policy();
        let strict = || Options {
            strict: true,
            ..correcting()
        };
        let dry = Options {
            dry_run: true,
            ..correcting()
        };
        assert_eq!(
            kinds(&run_with(&next, dir.path(), dry)),
            ["update:SECURITY.md"]
        );
        assert_eq!(get(dir.path(), "SECURITY.md"), OLD_POLICY);

        let r = run_with(&next, dir.path(), strict());
        assert_eq!(kinds(&r), ["update:SECURITY.md"]);
        assert_eq!((r.refusals.len(), r.warnings.len()), (0, 0));
        assert_eq!(get(dir.path(), "SECURITY.md"), NEW_POLICY);
        let recorded = entry(dir.path(), "SECURITY.md");
        assert_eq!(recorded.class, FileClass::Seed);
        assert_eq!(recorded.hash, Some(sha256(NEW_POLICY)));

        let again = run_with(&next, dir.path(), strict());
        assert_eq!(kinds(&again), ["seed-kept:SECURITY.md"]);
    }

    #[test]
    fn an_edited_wrong_policy_is_kept_with_a_warning_and_strict_refuses() {
        let (dir, next) = seeded_with_the_old_policy();
        let edited = format!("{OLD_POLICY}\nWrite to us.\n");
        put(dir.path(), "SECURITY.md", &edited);
        let r = run_with(&next, dir.path(), correcting());
        assert_eq!(kinds(&r), ["seed-kept:SECURITY.md"]);
        assert!(
            r.warnings[0].contains("Correct the text there"),
            "{:?}",
            r.warnings
        );
        assert_eq!(get(dir.path(), "SECURITY.md"), edited);
        let strict = Options {
            strict: true,
            ..correcting()
        };
        let refused = run_with(&next, dir.path(), strict);
        assert!(
            refused.refusals[0].ends_with("(--strict)"),
            "{:?}",
            refused.refusals
        );
    }

    #[test]
    fn the_repository_that_has_the_crates_keeps_the_policy_that_names_them() {
        let (dir, next) = seeded_with_the_old_policy();
        put(dir.path(), "crates/pahdk-core/Cargo.toml", "");
        put(dir.path(), "crates/pahdk-install/Cargo.toml", "");
        let r = run_with(&next, dir.path(), correcting());
        assert_eq!(kinds(&r), ["seed-kept:SECURITY.md"]);
        assert_eq!(r.warnings.len(), 0);
        assert_eq!(get(dir.path(), "SECURITY.md"), OLD_POLICY);
    }

    #[test]
    fn without_the_option_migrate_and_init_keep_a_wrong_policy_without_a_word() {
        let (dir, next) = seeded_with_the_old_policy();
        let r = run(&next, dir.path());
        assert_eq!(kinds(&r), ["seed-kept:SECURITY.md"]);
        assert_eq!(r.warnings.len(), 0);
        assert_eq!(get(dir.path(), "SECURITY.md"), OLD_POLICY);
    }

    #[test]
    fn a_render_stopped_after_it_replaced_the_policy_can_still_delete_its_orphan() {
        let old = [
            seed("SECURITY.md", OLD_POLICY),
            owned("gone.txt", "gone\n", Mode::Regular),
        ];
        let repo = git_repo(&[("README.md", "# mine\n")]);
        run(&contract_of(old.to_vec()), &repo.root);
        commit_all(&repo.root, "rendered");
        put(&repo.root, "SECURITY.md", NEW_POLICY);
        let next = contract_of(vec![seed("SECURITY.md", NEW_POLICY)]);
        let r = run_with(&next, &repo.root, correcting());
        assert_eq!(kinds(&r), ["unchanged:SECURITY.md", "delete:gone.txt"]);
        assert!(r.refusals.is_empty(), "{:?}", r.refusals);
        assert!(!has(&repo.root, "gone.txt"));
        assert_eq!(
            entry(&repo.root, "SECURITY.md").hash,
            Some(sha256(NEW_POLICY))
        );
    }

    #[test]
    fn a_kept_seed_remembers_the_hash_it_was_first_seeded_with() {
        let dir = tmp();
        run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        put(dir.path(), "README.md", "# mine\n");
        run(
            &contract_of(vec![seed("README.md", "# second\n")]),
            dir.path(),
        );
        assert_eq!(
            entry(dir.path(), "README.md").hash,
            Some(sha256("# first\n"))
        );
    }

    #[test]
    fn a_seed_with_no_recorded_hash_takes_the_hash_of_what_is_on_disk() {
        let dir = tmp();
        put(dir.path(), "README.md", "# mine\n");
        run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        assert_eq!(
            entry(dir.path(), "README.md").hash,
            Some(sha256("# mine\n"))
        );
    }

    #[test]
    fn seed_to_owned_is_refused_for_an_edited_seed() {
        let dir = tmp();
        run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        put(dir.path(), "README.md", "# mine\n");
        let r = run(&one("README.md", "# first\n"), dir.path());
        assert!(r.refusals[0].contains("was seeded and has been edited"));
        assert_eq!(get(dir.path(), "README.md"), "# mine\n");
    }

    #[test]
    fn seed_to_owned_with_force_overwrites_an_edited_seed() {
        let dir = tmp();
        run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        put(dir.path(), "README.md", "# mine\n");
        let r = run_with(&one("README.md", "# first\n"), dir.path(), force());
        assert!(r.refusals.is_empty());
        assert_eq!(get(dir.path(), "README.md"), "# first\n");
    }

    #[test]
    fn seed_to_owned_is_allowed_for_an_untouched_seed() {
        let dir = tmp();
        run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        let r = run(&one("README.md", "# second\n"), dir.path());
        assert!(r.refusals.is_empty());
        assert_eq!(kinds(&r), ["update:README.md"]);
        assert_eq!(get(dir.path(), "README.md"), "# second\n");
    }

    #[test]
    fn an_untouched_seed_that_already_matches_becomes_owned_without_a_write() {
        let dir = tmp();
        run(
            &contract_of(vec![seed("README.md", "# first\n")]),
            dir.path(),
        );
        let r = run(&one("README.md", "# first\n"), dir.path());
        assert_eq!(kinds(&r), ["unchanged:README.md"]);
        assert_eq!(entry(dir.path(), "README.md").class, FileClass::Owned);
    }

    #[test]
    fn owned_to_seed_leaves_the_file_and_records_it_as_a_seed() {
        let dir = tmp();
        run(&one("a.txt", "one\n"), dir.path());
        run(&contract_of(vec![seed("a.txt", "one\n")]), dir.path());
        assert_eq!(get(dir.path(), "a.txt"), "one\n");
        assert_eq!(entry(dir.path(), "a.txt").class, FileClass::Seed);
    }

    #[test]
    fn an_external_file_is_listed_never_written_hashed_or_touched() {
        let dir = tmp();
        put(dir.path(), "mise.lock", "lock\n");
        let r = run(&contract_of(vec![external("mise.lock")]), dir.path());
        assert_eq!(kinds(&r), ["external:mise.lock"]);
        assert_eq!(get(dir.path(), "mise.lock"), "lock\n");
        assert_eq!(
            entry(dir.path(), "mise.lock"),
            ManifestEntry {
                class: FileClass::External,
                hash: None,
                remove_on_detach: false,
                builtins: Vec::new(),
            }
        );
    }

    #[test]
    fn dry_run_plans_and_writes_nothing() {
        let dir = tmp();
        let r = run_with(&one("a.txt", "one\n"), dir.path(), dry());
        assert_eq!(kinds(&r), ["create:a.txt"]);
        assert!(r.dry_run);
        assert!(!has(dir.path(), "a.txt"));
        assert!(!has(dir.path(), ".pkl-gen"));
    }

    #[test]
    fn a_path_outside_the_repository_stops_the_run_before_anything_is_written() {
        let dir = tmp();
        let c = contract_of(vec![file("a.txt", "x\n"), file("../evil.txt", "x\n")]);
        assert!(fails(&c, dir.path(), &Options::default()).contains("escapes"));
        assert!(!has(dir.path(), "a.txt"));
    }

    #[test]
    fn paths_that_differ_only_by_case_stop_the_run() {
        let c = contract_of(vec![file("A.txt", "x\n"), file("a.txt", "y\n")]);
        assert_eq!(
            fails(&c, tmp().path(), &Options::default()),
            "A.txt and a.txt differ only by case"
        );
    }

    #[test]
    fn a_write_through_a_symlink_that_leaves_the_repository_is_refused() {
        let (dir, outside) = (tmp(), tmp());
        std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
        assert!(
            fails(&one("link/x.txt", "x\n"), dir.path(), &Options::default()).contains("symlink")
        );
        assert!(!has(outside.path(), "x.txt"));
    }

    #[test]
    fn a_root_that_is_not_a_directory_is_an_error() {
        let dir = tmp();
        put(dir.path(), "f", "x");
        let message = fails(
            &one("a.txt", "x\n"),
            &dir.path().join("f"),
            &Options::default(),
        );
        assert!(message.ends_with("f: not a directory"), "{message}");
        let message = fails(
            &one("a.txt", "x\n"),
            &dir.path().join("missing"),
            &Options::default(),
        );
        assert!(message.ends_with("missing: not a directory"), "{message}");
    }

    #[test]
    fn repair_rebuilds_the_manifest_from_files_equal_to_the_render_and_never_adopts_a_differing_file()
     {
        let dir = tmp();
        put(dir.path(), "same.txt", "s\n");
        put(dir.path(), "diff.txt", "mine\n");
        let c = contract_of(vec![
            file("same.txt", "s\n"),
            file("diff.txt", "theirs\n"),
            file("gone.txt", "g\n"),
            external("m.lock"),
        ]);
        let r = run_with(
            &c,
            dir.path(),
            Options {
                repair: true,
                ..Options::default()
            },
        );
        assert_eq!(manifest_paths(dir.path()), ["m.lock", "same.txt"]);
        assert_eq!(
            r.refusals,
            [
                "diff.txt: differs from the render, left out of the repaired manifest",
                "gone.txt: missing, left out of the repaired manifest"
            ]
        );
        assert_eq!(get(dir.path(), "diff.txt"), "mine\n");
        assert!(r.actions.is_empty());
    }

    #[test]
    fn repair_after_a_broken_manifest_lets_a_normal_run_continue() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        run(&c, dir.path());
        put(dir.path(), ".scaffold/manifest.json", "<<<<<<< x\n");
        assert!(fails(&c, dir.path(), &Options::default()).contains("--repair"));
        run_with(
            &c,
            dir.path(),
            Options {
                repair: true,
                ..Options::default()
            },
        );
        assert_eq!(kinds(&run(&c, dir.path())), ["unchanged:a.txt"]);
    }

    #[test]
    fn repair_with_dry_run_writes_nothing() {
        let dir = tmp();
        put(dir.path(), "a.txt", "one\n");
        let opts = Options {
            repair: true,
            dry_run: true,
            ..Options::default()
        };
        let r = run_with(&one("a.txt", "one\n"), dir.path(), opts);
        assert!(r.dry_run);
        assert!(!has(dir.path(), ".pkl-gen"));
    }

    #[test]
    fn a_readable_existing_file_is_adopted() {
        let dir = tmp();
        put(dir.path(), "ok.txt", "x\n");
        set_mode(dir.path(), "ok.txt", 0o644);
        assert_eq!(
            kinds(&run(&one("ok.txt", "x\n"), dir.path())),
            ["adopt:ok.txt"]
        );
    }

    #[test]
    fn pinned_uses_lines_get_their_version_comment_before_hashing_and_a_second_run_is_a_no_op() {
        let dir = tmp();
        let mut c = one(
            workflow_path!("x.yml"),
            &format!("jobs:\n  a:\n    steps:\n      - uses: actions/checkout@{SHA}\n"),
        );
        c.pins = vec![crate::contract::Pin {
            action: "actions/checkout".into(),
            sha: SHA.into(),
            version: "v7.0.1".into(),
        }];
        run(&c, dir.path());
        assert!(
            get(dir.path(), workflow_path!("x.yml"))
                .contains(&format!("actions/checkout@{SHA} # v7.0.1"))
        );
        assert_eq!(
            entry(dir.path(), workflow_path!("x.yml")).hash,
            Some(sha256(&get(dir.path(), workflow_path!("x.yml"))))
        );
        assert_eq!(
            kinds(&run(&c, dir.path())),
            ["unchanged:.github/workflows/x.yml"]
        );
    }

    #[test]
    fn a_pinned_uses_line_with_no_known_version_stops_the_run() {
        let c = one(
            workflow_path!("x.yml"),
            &format!("steps:\n  - uses: other/thing@{SHA}\n"),
        );
        assert!(
            fails(&c, tmp().path(), &Options::default())
                .contains("x.yml: line 2: no version known")
        );
    }

    #[test]
    fn version_comments_are_not_added_to_files_outside_workflows() {
        let dir = tmp();
        run(
            &one("notes.md", &format!("  - uses: actions/checkout@{SHA}\n")),
            dir.path(),
        );
        assert!(!get(dir.path(), "notes.md").contains('#'));
    }

    /// A git repository holding a render of `files`, committed.
    fn rendered(files: Vec<ContractFile>) -> crate::testutil::Repo {
        let repo = git_repo(&[(".gitignore", ".pkl-gen/lock\n.pkl-gen/stage/\n")]);
        run(&contract_of(files), &repo.root);
        commit_all(&repo.root, "render");
        repo
    }

    #[test]
    fn a_file_dropped_from_the_contract_is_deleted_when_the_tree_is_clean_and_the_file_is_tracked()
    {
        let repo = rendered(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]);
        let r = run(&one("a.txt", "one\n"), &repo.root);
        assert!(kinds(&r).contains(&"delete:b.txt".to_owned()));
        assert!(!has(&repo.root, "b.txt"));
        assert_eq!(manifest_paths(&repo.root), ["a.txt"]);
        assert_eq!(r.deleted, 1);
    }

    #[test]
    fn dry_run_shows_the_deletion_and_removes_nothing() {
        let repo = rendered(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]);
        let r = run_with(&one("a.txt", "one\n"), &repo.root, dry());
        assert!(kinds(&r).contains(&"delete:b.txt".to_owned()));
        assert!(has(&repo.root, "b.txt"));
        assert_eq!(r.deleted, 0);
    }

    #[test]
    fn a_dirty_tracked_tree_refuses_the_deletion_and_nothing_else_is_written() {
        let repo = rendered(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]);
        put(&repo.root, "other.md", "dirty\n");
        git(&repo.root, &["add", "other.md"]);
        let r = run(
            &contract_of(vec![file("a.txt", "NEW\n"), file("c.txt", "three\n")]),
            &repo.root,
        );
        assert!(refusals(&r).contains("not clean"));
        assert!(has(&repo.root, "b.txt"));
        assert!(!has(&repo.root, "c.txt"));
        assert_eq!(get(&repo.root, "a.txt"), "one\n");
    }

    #[test]
    fn dry_run_reports_a_guard_refusal_too() {
        let repo = rendered(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]);
        put(&repo.root, "a.txt", "edited\n");
        let r = run_with(
            &one("a.txt", "one\n"),
            &repo.root,
            Options {
                dry_run: true,
                force: true,
                ..Options::default()
            },
        );
        assert!(refusals(&r).contains("not clean"));
    }

    #[test]
    fn an_untracked_orphan_is_never_deleted() {
        let repo = git_repo(&[(".gitignore", ".pkl-gen/lock\n.pkl-gen/stage/\n")]);
        run(
            &contract_of(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]),
            &repo.root,
        );
        git(&repo.root, &["add", "a.txt", ".gitignore"]);
        git(&repo.root, &["commit", "-qm", "only a"]);
        let r = run(&one("a.txt", "one\n"), &repo.root);
        assert!(refusals(&r).contains("b.txt: not tracked by git"));
        assert!(has(&repo.root, "b.txt"));
    }

    #[test]
    fn an_orphan_edited_by_hand_and_committed_is_refused_and_force_deletes_it() {
        let repo = rendered(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]);
        put(&repo.root, "b.txt", "mine\n");
        commit_all(&repo.root, "hand edit");
        let refused = run(&one("a.txt", "one\n"), &repo.root);
        assert_eq!(
            refused.refusals,
            [
                "b.txt: no longer rendered, but it was edited by hand since the last render, so it is not deleted (use --force)"
            ]
        );
        assert!(has(&repo.root, "b.txt"));
        let forced = run_with(&one("a.txt", "one\n"), &repo.root, force());
        assert!(kinds(&forced).contains(&"delete:b.txt".to_owned()));
        assert!(!has(&repo.root, "b.txt"));
    }

    #[test]
    fn a_hand_edited_file_a_recipe_moved_is_kept_and_forgotten_while_the_merged_file_renders() {
        let old = workflow_path!("scan-zizmor.yml");
        let mut merged = file(workflow_path!("scan-analysis.yml"), "all\n");
        merged.builtins = vec!["zizmor".into()];
        let repo = rendered(vec![file(old, "one\n")]);
        put(&repo.root, old, "mine\n");
        commit_all(&repo.root, "hand edit");
        let r = run(&contract_of(vec![merged]), &repo.root);
        assert!(r.refusals.is_empty(), "{:?}", r.refusals);
        assert!(kinds(&r).contains(&format!("forget:{old}")));
        assert_eq!(get(&repo.root, old), "mine\n");
        assert!(has(&repo.root, workflow_path!("scan-analysis.yml")));
        assert_eq!(
            manifest_paths(&repo.root),
            [workflow_path!("scan-analysis.yml")]
        );
    }

    #[test]
    fn an_orphan_that_is_already_gone_is_simply_dropped_from_the_manifest() {
        let repo = rendered(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]);
        git(&repo.root, &["rm", "-q", "b.txt"]);
        git(&repo.root, &["commit", "-qm", "removed by hand"]);
        let r = run(&one("a.txt", "one\n"), &repo.root);
        assert!(r.refusals.is_empty());
        assert!(kinds(&r).contains(&"forget:b.txt".to_owned()));
        assert_eq!(manifest_paths(&repo.root), ["a.txt"]);
    }

    #[test]
    fn a_seed_or_external_file_dropped_from_the_contract_is_left_alone_and_dropped_from_the_manifest()
     {
        let repo = rendered(vec![file("a.txt", "one\n")]);
        run(
            &contract_of(vec![
                file("a.txt", "one\n"),
                seed("s.txt", "seed\n"),
                external("mise.lock"),
            ]),
            &repo.root,
        );
        put(&repo.root, "mise.lock", "lock\n");
        commit_all(&repo.root, "seed and lock");
        let r = run(&one("a.txt", "one\n"), &repo.root);
        assert!(kinds(&r).iter().all(|k| !k.starts_with("delete")));
        assert_eq!(get(&repo.root, "s.txt"), "seed\n");
        assert_eq!(get(&repo.root, "mise.lock"), "lock\n");
        assert_eq!(manifest_paths(&repo.root), ["a.txt"]);
    }

    #[test]
    fn without_orphans_git_is_not_needed_at_all() {
        let dir = tmp();
        assert!(run(&one("a.txt", "one\n"), dir.path()).refusals.is_empty());
    }

    #[test]
    fn an_orphan_in_a_directory_that_is_not_a_git_repository_is_refused() {
        let dir = tmp();
        run(
            &contract_of(vec![file("a.txt", "one\n"), file("b.txt", "two\n")]),
            dir.path(),
        );
        let r = run(&one("a.txt", "one\n"), dir.path());
        assert!(refusals(&r).contains("not a git repository"));
        assert!(has(dir.path(), "b.txt"));
    }

    #[test]
    fn a_file_outside_the_repo_cannot_be_deleted_through_a_path_in_the_manifest() {
        let repo = rendered(vec![file("a.txt", "one\n")]);
        let mut m = read_manifest(&repo.root).unwrap();
        m.files.insert(
            "../evil.txt".into(),
            ManifestEntry {
                class: FileClass::Owned,
                hash: Some(sha256("x")),
                remove_on_detach: false,
                builtins: Vec::new(),
            },
        );
        put(
            &repo.root,
            ".scaffold/manifest.json",
            &crate::manifest::serialise_manifest(&m),
        );
        commit_all(&repo.root, "tampered manifest");
        assert!(fails(&one("a.txt", "one\n"), &repo.root, &Options::default()).contains("escapes"));
    }

    #[test]
    fn the_exec_bit_is_set_when_the_contract_says_so_and_the_content_is_unchanged() {
        let dir = tmp();
        run(&one("run.sh", "#!/bin/sh\n"), dir.path());
        let exec = contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Executable)]);
        assert_eq!(kinds(&run(&exec, dir.path())), ["chmod:run.sh"]);
        assert_eq!(mode_of(dir.path(), "run.sh"), "0755");
        assert_eq!(kinds(&run(&exec, dir.path())), ["unchanged:run.sh"]);
    }

    #[test]
    fn the_exec_bit_is_cleared_when_the_contract_drops_it() {
        let dir = tmp();
        run(
            &contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Executable)]),
            dir.path(),
        );
        assert_eq!(
            kinds(&run(&one("run.sh", "#!/bin/sh\n"), dir.path())),
            ["chmod:run.sh"]
        );
        assert_eq!(mode_of(dir.path(), "run.sh"), "0644");
    }

    #[test]
    fn an_exec_bit_removed_by_hand_is_restored_on_the_next_render() {
        let dir = tmp();
        let exec = contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Executable)]);
        run(&exec, dir.path());
        set_mode(dir.path(), "run.sh", 0o644);
        run(&exec, dir.path());
        assert_eq!(mode_of(dir.path(), "run.sh"), "0755");
    }

    #[test]
    fn an_adopted_file_with_a_wrong_exec_bit_is_adopted_and_fixed() {
        let dir = tmp();
        put(dir.path(), "run.sh", "#!/bin/sh\n");
        let exec = contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Executable)]);
        assert_eq!(
            kinds(&run(&exec, dir.path())),
            ["adopt:run.sh", "chmod:run.sh"]
        );
        assert_eq!(mode_of(dir.path(), "run.sh"), "0755");
    }

    #[test]
    fn dry_run_reports_the_mode_change_and_does_not_make_it() {
        let dir = tmp();
        run(&one("run.sh", "#!/bin/sh\n"), dir.path());
        let exec = contract_of(vec![owned("run.sh", "#!/bin/sh\n", Mode::Executable)]);
        assert_eq!(kinds(&run_with(&exec, dir.path(), dry())), ["chmod:run.sh"]);
        assert_eq!(mode_of(dir.path(), "run.sh"), "0644");
    }

    #[test]
    fn a_seed_file_keeps_the_mode_the_user_gave_it() {
        let dir = tmp();
        run(&contract_of(vec![seed("s.sh", "#!/bin/sh\n")]), dir.path());
        set_mode(dir.path(), "s.sh", 0o755);
        assert_eq!(
            kinds(&run(
                &contract_of(vec![seed("s.sh", "#!/bin/sh\n")]),
                dir.path()
            )),
            ["seed-kept:s.sh"]
        );
        assert_eq!(mode_of(dir.path(), "s.sh"), "0755");
    }

    fn held_lock(dir: &Path) {
        put(
            dir,
            ".pkl-gen/lock",
            &format!(
                "{{\"pid\":{},\"started\":\"{}\"}}",
                std::process::id(),
                now_iso()
            ),
        );
    }

    fn now_iso() -> String {
        time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    }

    #[test]
    fn a_render_refuses_to_run_while_another_run_holds_the_lock_and_writes_nothing() {
        let dir = tmp();
        held_lock(dir.path());
        let opts = Options {
            lock: LockOptions {
                ci: false,
                ..LockOptions::default()
            },
            ..Options::default()
        };
        assert!(fails(&one("a.txt", "one\n"), dir.path(), &opts).contains("is held by process"));
        assert!(!has(dir.path(), "a.txt"));
    }

    #[test]
    fn the_lock_is_released_after_a_run_and_after_a_refusal() {
        let dir = tmp();
        run(&one("a.txt", "one\n"), dir.path());
        assert!(!has(dir.path(), ".pkl-gen/lock"));
        put(dir.path(), "a.txt", "hand\n");
        let r = run(&one("a.txt", "two\n"), dir.path());
        assert_eq!(r.refusals.len(), 1);
        assert!(!has(dir.path(), ".pkl-gen/lock"));
    }

    #[test]
    fn the_lock_is_released_after_an_error() {
        let dir = tmp();
        let c = contract_of(vec![file("a.txt", "x\n"), file("../evil.txt", "x\n")]);
        assert!(apply(&c, dir.path(), &Options::default()).is_err());
        assert!(!has(dir.path(), ".pkl-gen/lock"));
    }

    #[test]
    fn dry_run_does_not_take_the_lock() {
        let dir = tmp();
        held_lock(dir.path());
        assert_eq!(
            kinds(&run_with(&one("a.txt", "one\n"), dir.path(), dry())),
            ["create:a.txt"]
        );
    }

    #[test]
    fn the_package_version_is_recorded_in_the_manifest_and_kept_when_a_later_run_has_none() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        let with = |v: &str| Options {
            package_version: Some(v.into()),
            ..Options::default()
        };
        run_with(&c, dir.path(), with("0.2.0"));
        assert_eq!(
            read_manifest(dir.path())
                .unwrap()
                .package_version
                .as_deref(),
            Some("0.2.0")
        );
        run(&c, dir.path());
        assert_eq!(
            read_manifest(dir.path())
                .unwrap()
                .package_version
                .as_deref(),
            Some("0.2.0")
        );
        run_with(&c, dir.path(), with("0.3.0"));
        assert_eq!(
            read_manifest(dir.path())
                .unwrap()
                .package_version
                .as_deref(),
            Some("0.3.0")
        );
    }

    fn presets_of(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn the_presets_of_a_render_are_recorded_and_a_render_with_none_clears_them() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        let with = |p: &[(&str, &str)]| Options {
            presets: presets_of(p),
            ..Options::default()
        };
        run_with(
            &c,
            dir.path(),
            with(&[("presets/a.pkl", "h1"), ("presets/b.pkl", "h2")]),
        );
        assert_eq!(
            read_manifest(dir.path()).unwrap().presets,
            presets_of(&[("presets/a.pkl", "h1"), ("presets/b.pkl", "h2")])
        );
        run_with(&c, dir.path(), with(&[("presets/a.pkl", "h3")]));
        assert_eq!(
            read_manifest(dir.path()).unwrap().presets,
            presets_of(&[("presets/a.pkl", "h3")])
        );
        run(&c, dir.path());
        assert!(read_manifest(dir.path()).unwrap().presets.is_empty());
    }

    #[test]
    fn a_dry_run_and_a_refused_render_do_not_record_presets() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        let opts = |dry_run: bool| Options {
            dry_run,
            presets: presets_of(&[("presets/a.pkl", "h1")]),
            ..Options::default()
        };
        run_with(&c, dir.path(), opts(true));
        assert!(!dir.path().join(".pkl-gen/manifest.json").exists());
        put(dir.path(), "a.txt", "mine\n");
        let r = run_with(&c, dir.path(), opts(false));
        assert!(!refusals(&r).is_empty());
        assert!(!dir.path().join(".pkl-gen/manifest.json").exists());
    }

    #[test]
    fn repair_records_the_presets_too() {
        let dir = tmp();
        let c = one("a.txt", "one\n");
        let opts = |repair: bool| Options {
            repair,
            presets: presets_of(&[("presets/a.pkl", "h1")]),
            ..Options::default()
        };
        run_with(&c, dir.path(), opts(false));
        run_with(&c, dir.path(), opts(true));
        assert_eq!(
            read_manifest(dir.path()).unwrap().presets,
            presets_of(&[("presets/a.pkl", "h1")])
        );
    }

    #[test]
    fn the_detach_flag_of_an_owned_file_is_recorded_in_the_manifest() {
        let dir = tmp();
        let flagged = ContractFile {
            remove_on_detach: Some(true),
            builtins: Vec::new(),
            replaced_jobs: Vec::new(),
            added_jobs: Vec::new(),
            removed_jobs: Vec::new(),
            ..file("up.yml", "x\n")
        };
        run(
            &contract_of(vec![flagged, file("a.txt", "one\n")]),
            dir.path(),
        );
        assert_eq!(
            entry(dir.path(), "up.yml"),
            ManifestEntry {
                class: FileClass::Owned,
                hash: Some(sha256("x\n")),
                remove_on_detach: true,
                builtins: Vec::new(),
            }
        );
        assert!(!entry(dir.path(), "a.txt").remove_on_detach);
    }

    #[test]
    fn repair_keeps_the_package_version_and_the_detach_flag() {
        let dir = tmp();
        let c = contract_of(vec![ContractFile {
            remove_on_detach: Some(true),
            builtins: Vec::new(),
            replaced_jobs: Vec::new(),
            added_jobs: Vec::new(),
            removed_jobs: Vec::new(),
            ..file("up.yml", "x\n")
        }]);
        let opts = || Options {
            package_version: Some("0.2.0".into()),
            ..Options::default()
        };
        run_with(&c, dir.path(), opts());
        run_with(
            &c,
            dir.path(),
            Options {
                repair: true,
                ..opts()
            },
        );
        let m = read_manifest(dir.path()).unwrap();
        assert_eq!(m.package_version.as_deref(), Some("0.2.0"));
        assert!(m.files["up.yml"].remove_on_detach);
    }

    #[test]
    fn a_case_only_rename_is_refused_with_nothing_written_and_the_old_file_intact() {
        let dir = tmp();
        run(&one("readme.md", "one\n"), dir.path());
        let r = run(&one("README.md", "two\n"), dir.path());
        assert!(refusals(&r).contains("readme.md and README.md differ only by case"));
        assert_eq!(get(dir.path(), "readme.md"), "one\n");
        assert_eq!(r.written, 0);
    }

    #[test]
    fn force_does_not_override_a_case_only_rename() {
        let dir = tmp();
        run(&one("readme.md", "one\n"), dir.path());
        let r = run_with(&one("README.md", "two\n"), dir.path(), force());
        assert!(refusals(&r).contains("differ only by case"));
        assert_eq!(get(dir.path(), "readme.md"), "one\n");
    }

    #[test]
    fn dry_run_reports_a_case_only_rename_as_a_refusal_too() {
        let dir = tmp();
        run(&one("readme.md", "one\n"), dir.path());
        assert!(
            refusals(&run_with(&one("README.md", "two\n"), dir.path(), dry()))
                .contains("differ only by case")
        );
    }

    #[test]
    fn a_rename_to_a_different_name_is_still_an_ordinary_orphan() {
        let repo = rendered(vec![file("readme.md", "one\n")]);
        let r = run(&one("docs/readme.md", "one\n"), &repo.root);
        assert!(r.refusals.is_empty());
        assert!(kinds(&r).contains(&"delete:readme.md".to_owned()));
    }

    #[test]
    fn action_text_uses_the_typescript_names() {
        let all = [
            (Kind::Create, "create"),
            (Kind::Update, "update"),
            (Kind::Unchanged, "unchanged"),
            (Kind::Adopt, "adopt"),
            (Kind::Seed, "seed"),
            (Kind::SeedKept, "seed-kept"),
            (Kind::External, "external"),
            (Kind::Chmod, "chmod"),
            (Kind::Delete, "delete"),
            (Kind::Forget, "forget"),
        ];
        for (kind, name) in all {
            assert_eq!(
                Action {
                    kind,
                    path: "p".into()
                }
                .to_string(),
                format!("{name}:p")
            );
        }
    }

    /// A repository whose `core.fileMode` is false, so the render reads each file's mode from git's index (ADR-0055).
    fn index_repo(files: &[(&str, &str)]) -> crate::testutil::Repo {
        let repo = git_repo(files);
        git(&repo.root, &["config", "core.fileMode", "false"]);
        repo
    }

    fn exec(path: &str, content: &str) -> ContractFile {
        owned(path, content, Mode::Executable)
    }

    #[test]
    fn on_the_index_path_a_tracked_file_that_should_be_executable_warns_with_the_git_command() {
        let repo = index_repo(&[("run.sh", "#!/bin/sh\n")]);
        let r = run(
            &contract_of(vec![exec("run.sh", "#!/bin/sh\n")]),
            &repo.root,
        );
        assert_eq!(kinds(&r), ["adopt:run.sh"]);
        assert_eq!(
            r.warnings,
            [
                "run.sh: git records it as not executable, but the render wants it executable: run `git update-index --chmod=+x run.sh`"
            ]
        );
        assert!(r.refusals.is_empty());
    }

    #[test]
    fn on_the_index_path_a_tracked_executable_that_should_not_be_warns_with_minus_x() {
        let repo = index_repo(&[("run.sh", "#!/bin/sh\n")]);
        git(&repo.root, &["update-index", "--chmod=+x", "run.sh"]);
        let r = run(&one("run.sh", "#!/bin/sh\n"), &repo.root);
        assert_eq!(
            r.warnings,
            [
                "run.sh: git records it as executable, but the render wants it not executable: run `git update-index --chmod=-x run.sh`"
            ]
        );
    }

    #[test]
    fn on_the_index_path_an_untracked_file_that_should_be_executable_warns_to_add_it() {
        let repo = index_repo(&[("a.txt", "a\n")]);
        let r = run(
            &contract_of(vec![exec("new.sh", "#!/bin/sh\n")]),
            &repo.root,
        );
        assert_eq!(
            r.warnings,
            [
                "new.sh: the render wants it executable and git does not track it yet: after the render, run `git add --chmod=+x new.sh`"
            ]
        );
        assert!(has(&repo.root, "new.sh"));
    }

    #[test]
    fn on_the_index_path_a_file_with_the_right_mode_or_untracked_and_regular_is_silent() {
        let repo = index_repo(&[("a.txt", "a\n")]);
        git(&repo.root, &["update-index", "--chmod=+x", "a.txt"]);
        let r = run(
            &contract_of(vec![exec("a.txt", "a\n"), file("b.txt", "b\n")]),
            &repo.root,
        );
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn strict_turns_an_index_mode_warning_into_a_refusal_before_anything_is_written() {
        let repo = index_repo(&[("a.txt", "a\n")]);
        let r = run_with(
            &contract_of(vec![exec("new.sh", "#!/bin/sh\n")]),
            &repo.root,
            Options {
                strict: true,
                ..Options::default()
            },
        );
        assert_eq!(r.refusals.len(), 1);
        assert!(r.refusals[0].ends_with("(--strict)"), "{:?}", r.refusals);
        assert!(!has(&repo.root, "new.sh"));
    }

    #[test]
    fn on_the_filesystem_path_a_mode_difference_is_a_chmod_and_never_a_warning() {
        let repo = git_repo(&[("run.sh", "#!/bin/sh\n")]);
        let r = run(
            &contract_of(vec![exec("run.sh", "#!/bin/sh\n")]),
            &repo.root,
        );
        assert!(r.warnings.is_empty());
        assert_eq!(mode_of(&repo.root, "run.sh"), "0755");
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let path = ApplyError::from(PathError::Escapes {
            path: "..".to_owned(),
        });
        let contract = ApplyError::from(crate::contract::ContractError::ListedTwice {
            path: "c".to_owned(),
        });
        let lock = ApplyError::from(crate::lock::LockError::LostRace);
        let manifest = ApplyError::from(crate::manifest::ManifestError::Two);
        for error in [path, contract, lock, manifest] {
            assert_eq!(error.source().unwrap().to_string(), error.to_string());
        }
        let io = ApplyError::Io {
            what: "a".to_owned(),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(io.source().unwrap().to_string(), "denied");
        assert_eq!(io.to_string(), "a: denied");
    }
}
