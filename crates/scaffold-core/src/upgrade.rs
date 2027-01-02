//! `upgrade <version>`: rewrites the amends URI, its checksum and the runner pin, refreshes mise, and renders with the new
//! runner. Nothing is written until the release's checksums file has been downloaded and its attestation verified. A downgrade
//! then moves back the files a newer version moved (ADR-0074), before the pins change. If the config does not evaluate or mise
//! fails, every file it or this command touched is put back, moves included. Ported from `runner/src/upgrade.ts`.

use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::attestation::ReleaseSigner;
use crate::checksums::{checksum_asset_url, find_checksum};
use crate::config_name::refuse_old_name;
use crate::contract::{Contract, FileClass};
use crate::dependency_dashboard;
use crate::lock::{LockError, LockOptions, acquire_lock};
use crate::lockcheck::{WINDOWS_PLATFORM, check_runner_lock, tools_without_platform};
use crate::manifest::{
    MANIFEST_PATH, Manifest, ManifestEntry, ManifestError, OLD_MANIFEST_PATH, find_manifest,
    read_manifest, serialise_manifest, sha256,
};
use crate::path_moves::Undo;
use crate::pins::{
    MISE_CONFIG, NewPins, PinError, RUNNER_TOOL, count_package_imports, moved_imports, read_pins,
    runner_options, write_pins,
};
use crate::release_automerge;
use crate::semver::{compare_semver, parse_semver};

pub const REPO: &str = "pantheon-org/pantheon-scaffold";
pub const RELEASE_BASE: &str =
    "https://github.com/pantheon-org/pantheon-scaffold/releases/download";

#[derive(Debug, PartialEq, Eq)]
pub struct UpgradeError(pub String);

impl std::fmt::Display for UpgradeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for UpgradeError {}

/// The five things upgrade reaches outside the repository for. Each can be replaced, which is how the tests run without a
/// release.
pub trait Deps {
    /// Fetches `url` and returns its body as text.
    ///
    /// # Errors
    /// Returns the message to show when the request fails or the response is not a successful status.
    fn fetch_text(&self, url: &str) -> Result<String, String>;
    /// Fails unless the file has a valid build provenance attestation made by `signer`: the release workflow, on the release tag.
    ///
    /// # Errors
    /// Returns the verifier's error message when the file fails verification or the verifier cannot be run.
    fn verify_attestation(&self, file: &Path, signer: &ReleaseSigner) -> Result<(), String>;
    /// Runs a program and returns its exit code. The error is a program that could not be started.
    ///
    /// # Errors
    /// Returns an error when `cmd` is empty or the program cannot be started.
    fn exec(&self, cmd: &[&str], cwd: &Path) -> Result<i32, String>;
    /// Evaluates a config with pkl and says what went wrong when it cannot be evaluated. The result is not looked at: only whether
    /// the config, with its imports and Presets, evaluates against its package. pkl runs in `root`, as it does for `render`, because the
    /// `auto` options look there for the files of the repository.
    ///
    /// # Errors
    /// Returns the pkl error message when the config cannot be evaluated.
    fn evaluate(&self, config: &Path, root: &Path) -> Result<(), String>;
    /// The contract the config in the repository at `root` gives with the package it pins now, which a downgrade reads for the moves it
    /// has to undo.
    ///
    /// # Errors
    /// Returns the message when the config cannot be evaluated or its contract is not one this runner understands.
    fn contract(&self, config: &Path, root: &Path) -> Result<Contract, String>;
}

/// The real thing: the release over HTTPS, `gh attestation verify`, `mise`, and `pkl`.
#[derive(Debug)]
pub struct SystemDeps {
    pub gh: OsString,
    pub mise: OsString,
    /// How pkl is run for the evaluation that comes before the pins move.
    pub eval: crate::pkl::EvalOptions,
    /// A folder whose mise config is trusted for this run: the throwaway copy a dry run previews in.
    pub trusted: Option<PathBuf>,
}

impl Default for SystemDeps {
    fn default() -> Self {
        Self {
            gh: "gh".into(),
            mise: "mise".into(),
            eval: crate::pkl::EvalOptions::default(),
            trusted: None,
        }
    }
}

impl Deps for SystemDeps {
    fn fetch_text(&self, url: &str) -> Result<String, String> {
        crate::http::get_text(url, std::time::Duration::from_secs(15)).map_err(|e| e.to_string())
    }

    fn verify_attestation(&self, file: &Path, signer: &ReleaseSigner) -> Result<(), String> {
        let output = std::process::Command::new(&self.gh)
            .args(["attestation", "verify"])
            .arg(file)
            .args(signer.gh_args())
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("could not run gh: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(if said.is_empty() {
            format!(
                "gh attestation verify exited {}",
                output.status.code().unwrap_or(-1)
            )
        } else {
            said
        })
    }

    fn exec(&self, cmd: &[&str], cwd: &Path) -> Result<i32, String> {
        let (program, args) = cmd
            .split_first()
            .ok_or_else(|| "no command to run".to_owned())?;
        let program: OsString = if *program == "mise" {
            self.mise.clone()
        } else {
            (*program).into()
        };
        let mut command = std::process::Command::new(program);
        if let Some(folder) = &self.trusted {
            command.env("MISE_TRUSTED_CONFIG_PATHS", folder);
        }
        let status = command
            .args(args)
            .current_dir(cwd)
            .stdin(std::process::Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        Ok(status.code().unwrap_or(-1))
    }

    fn evaluate(&self, config: &Path, root: &Path) -> Result<(), String> {
        crate::pkl::eval_contract_json(config, root, &self.eval)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn contract(&self, config: &Path, root: &Path) -> Result<Contract, String> {
        crate::pkl::eval_contract_json(config, root, &self.eval)
            .and_then(|json| crate::contract::parse_contract(&json))
            .map_err(|e| e.to_string())
    }
}

/// A Preset whose imports of the package move with the config: where it is, what it will say, and how many imports move.
struct PresetMove {
    path: PathBuf,
    /// The path as the report shows it, relative to the repository.
    shown: String,
    text: String,
    imports: usize,
}

impl PresetMove {
    /// The line of the report.
    fn line(&self) -> String {
        let imports = match self.imports {
            1 => "1 import".to_owned(),
            n => format!("{n} imports"),
        };
        format!("{}: {imports} of the package", self.shown)
    }
}

/// The Presets, every `.pkl` file under `presets/` next to the config, that import the package at another version or checksum than
/// the new one. A Preset left at the old version would make pkl stop with `Module version conflict`.
fn preset_moves(
    root: &Path,
    config: &str,
    version: &str,
    checksum: &str,
) -> Result<Vec<PresetMove>, UpgradeError> {
    let folder = root.join(config);
    let folder = folder.parent().unwrap_or(root);
    let mut moves = Vec::new();
    for relative in crate::presets::files(folder) {
        let path = folder.join(&relative);
        let shown = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let text = std::fs::read_to_string(&path)
            .map_err(|e| UpgradeError(format!("{shown} could not be read: {e}")))?;
        if let Some((text, imports)) = moved_imports(&text, &NewPins { version, checksum })? {
            moves.push(PresetMove {
                path,
                shown,
                text,
                imports,
            });
        }
    }
    Ok(moves)
}

#[derive(Debug, Default)]
pub struct UpgradeOptions {
    pub config: Option<String>,
    pub dry_run: bool,
    pub force: bool,
    pub no_render: bool,
    pub strict: bool,
    pub base_url: Option<String>,
    pub lock: LockOptions,
}

#[derive(Debug, PartialEq, Eq)]
pub struct UpgradeReport {
    pub from: String,
    pub to: String,
    pub changes: Vec<String>,
    pub dry_run: bool,
    pub render_exit: Option<i32>,
    pub warnings: Vec<String>,
    /// When `--strict` refuses an unset `releaseAutomerge`: the notice is a failure, so `upgrade` changes nothing.
    pub refusal: Option<String>,
}

impl From<PinError> for UpgradeError {
    fn from(e: PinError) -> Self {
        Self(e.to_string())
    }
}
impl From<LockError> for UpgradeError {
    fn from(e: LockError) -> Self {
        Self(e.to_string())
    }
}
impl From<ManifestError> for UpgradeError {
    fn from(e: ManifestError) -> Self {
        Self(e.to_string())
    }
}

fn json(text: &str) -> String {
    serde_json::to_string(text).expect("a string serialises")
}

/// A file as it was, to put back: its path and its bytes, or `None` when it did not exist.
struct Backup {
    path: PathBuf,
    bytes: Option<Vec<u8>>,
}

/// Reads a file to put back. One that is there and cannot be read is an error: taken for a missing file, `restore` would delete it.
fn backup(path: PathBuf) -> Result<Backup, UpgradeError> {
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            return Err(UpgradeError(format!(
                "{} could not be read, so nothing was changed: {e}",
                path.display()
            )));
        }
    };
    Ok(Backup { path, bytes })
}

/// Puts every file back. Returns what could not be put back, so a failure to restore is never silent.
fn restore(saved: &[Backup]) -> Vec<String> {
    let mut failed = Vec::new();
    for b in saved {
        let result = match &b.bytes {
            Some(bytes) => crate::atomic::write(&b.path, bytes),
            None => match std::fs::remove_file(&b.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        };
        if let Err(e) = result {
            failed.push(format!("restoring {} failed: {e}", b.path.display()));
        }
    }
    failed
}

/// Undoes a failed upgrade and returns its error, with every file that could not be put back named. The moved files go first, so the
/// bytes are then written to the paths they were read from.
fn put_back(
    root: &Path,
    back: Option<&Undo<'_>>,
    saved: &[Backup],
    mut error: UpgradeError,
) -> UpgradeError {
    let mut failures = back.map_or_else(Vec::new, |b| b.reverse(root));
    failures.extend(restore(saved));
    for failure in failures {
        error.0.push_str(&format!("; {failure}"));
    }
    error
}

/// The manifest entry of `.mise.toml` when it is an owned file whose text still matches, so the pin edit can be recorded
/// there and the render that follows does not read it as a hand edit. A `.mise.toml` that was edited by hand, a seeded one,
/// or no manifest: nothing is recorded, and the render judges the file as it did before.
struct Seal {
    manifest: Manifest,
    entry: ManifestEntry,
}

fn sealed_mise(root: &Path) -> Result<Option<Seal>, UpgradeError> {
    let mise = root.join(MISE_CONFIG);
    // A repository with no manifest reads as an empty one, which has no entry for .mise.toml, so nothing is sealed.
    let manifest = read_manifest(root)?;
    let text = String::from_utf8_lossy(
        &std::fs::read(&mise).map_err(|e| UpgradeError(format!("{MISE_CONFIG}: {e}")))?,
    )
    .into_owned();
    Ok(manifest
        .files
        .get(MISE_CONFIG)
        .filter(|e| {
            e.class == FileClass::Owned && e.hash.as_deref() == Some(sha256(&text).as_str())
        })
        .cloned()
        .map(|entry| Seal { manifest, entry }))
}

fn record_seal(root: &Path, seal: Seal) -> Result<(), UpgradeError> {
    let Seal {
        mut manifest,
        entry,
    } = seal;
    let text = std::fs::read(root.join(MISE_CONFIG))
        .map_err(|e| UpgradeError(format!("{MISE_CONFIG}: {e}")))?;
    manifest.files.insert(
        MISE_CONFIG.to_owned(),
        ManifestEntry {
            hash: Some(sha256(&String::from_utf8_lossy(&text))),
            ..entry
        },
    );
    // A seal exists only where a manifest does, so this is the file it was read from.
    let path = find_manifest(root)?.unwrap_or(MANIFEST_PATH);
    crate::atomic::write(&root.join(path), serialise_manifest(&manifest))
        .map_err(|e| UpgradeError(format!("{path}: {e}")))
}

/// Downloads the release's checksums file and returns the package checksum, after the attestation says the file is genuine.
///
/// # Errors
/// Returns an error when the checksums file cannot be fetched, a temporary folder or file cannot be made, the attestation check fails, or the checksums text has no unique checksum for the package.
pub fn verified_checksum(
    version: &str,
    base: &str,
    deps: &dyn Deps,
) -> Result<String, UpgradeError> {
    let url = checksum_asset_url(base, version);
    let text = deps
        .fetch_text(&url)
        .map_err(|e| UpgradeError(format!("could not fetch {url}: {e}")))?;
    {
        // The file lives in a folder only this run can use, and is removed when the check is over, passed or not.
        let dir = tempfile::Builder::new()
            .prefix("scaffold-checksums-")
            .tempdir()
            .map_err(|e| UpgradeError(format!("could not make a temporary folder: {e}")))?;
        let file = dir.path().join("checksums.txt");
        std::fs::write(&file, &text)
            .map_err(|e| UpgradeError(format!("could not write {}: {e}", file.display())))?;
        let signer = ReleaseSigner::new(REPO, format!("v{version}"));
        deps.verify_attestation(&file, &signer)
            .map_err(|e| UpgradeError(format!("attestation check failed for {url}: {e}")))?;
    }
    find_checksum(&text, &format!("pantheon-scaffold@{version}"))
        .map_err(|e| UpgradeError(e.to_string()))
}

/// Upgrades the repository to `requested`: verifies the release checksum, moves the pins and the Presets that import the package, refreshes mise, and renders with the new runner unless `opts.no_render`.
///
/// # Errors
/// Returns an error when the requested version is not a version, is already pinned or is older without `--force`, the config, pins or Presets cannot be read or written, the config sets `runnerVersion` to an expression, the release checksum cannot be verified, the lock cannot be taken, a file it may have to put back cannot be read, evaluating the config fails, mise or the lock check fails (the touched files are restored, the ones a downgrade moved back included), or the render cannot be started.
pub fn upgrade(
    root: &Path,
    requested: &str,
    opts: &UpgradeOptions,
    deps: &dyn Deps,
) -> Result<UpgradeReport, UpgradeError> {
    let to = requested.strip_prefix('v').unwrap_or(requested);
    if parse_semver(to).is_none() {
        return Err(UpgradeError(format!(
            "{} is not a version",
            json(requested)
        )));
    }
    let config = config_name(root, opts)?;
    let pins = read_pins(root, config)?;
    let from = pins.package_version.clone();
    let direction = check_direction(to, &from, opts.force)?;

    let config_text = std::fs::read_to_string(root.join(config))
        .map_err(|e| UpgradeError(format!("{config}: {e}")))?;
    let runner_options = runner_options(&config_text, config)?;
    let unset = unset_options(root, &config_text);
    let mut warnings: Vec<String> = unset.iter().map(|u| u.notice.to_owned()).collect();
    if !warnings.is_empty() && opts.strict {
        return Ok(UpgradeReport {
            from,
            to: to.to_owned(),
            changes: Vec::new(),
            dry_run: opts.dry_run,
            render_exit: None,
            warnings: Vec::new(),
            refusal: Some(warnings.join("\n")),
        });
    }
    let checksum = verified_checksum(to, opts.base_url.as_deref().unwrap_or(RELEASE_BASE), deps)?;
    let imports = count_package_imports(root, config)?;
    let imports_note = match imports {
        0 => String::new(),
        1 => ", 1 import of the package".to_owned(),
        n => format!(", {n} imports of the package"),
    };
    let moves = preset_moves(root, config, to, &checksum)?;
    let pinned = (direction == Ordering::Less)
        .then(|| pinned_contract(root, config, deps, &mut warnings))
        .flatten();
    let back = pinned
        .as_ref()
        .map(|c| Undo::plan(c, root, to))
        .transpose()
        .map_err(|e| UpgradeError(e.to_string()))?;
    let mut changes: Vec<String> = back.iter().flat_map(Undo::lines).collect();
    changes.push(format!(
        "{config}: {from} -> {to}, checksum {}...{imports_note}",
        &checksum[..12]
    ));
    for old in runner_options.iter().filter(|old| *old != to) {
        changes.push(format!("{config}: runnerVersion {old} -> {to}"));
    }
    for u in &unset {
        changes.push(format!("{config}: added {}", u.line));
    }
    changes.push(format!(
        "{MISE_CONFIG}: {RUNNER_TOOL} {} -> {to}",
        pins.runner_version
    ));
    changes.extend(moves.iter().map(PresetMove::line));
    let report = |render_exit: Option<i32>, dry_run: bool, locked: &[String]| UpgradeReport {
        from: from.clone(),
        to: to.to_owned(),
        changes: changes.clone(),
        dry_run,
        render_exit,
        warnings: warnings.iter().chain(locked).cloned().collect(),
        refusal: None,
    };
    if opts.dry_run {
        return Ok(report(None, true, &[]));
    }

    let lock = acquire_lock(root, &opts.lock)?;
    let touched = [
        config,
        MISE_CONFIG,
        "mise.lock",
        MANIFEST_PATH,
        OLD_MANIFEST_PATH,
    ];
    let saved = touched
        .into_iter()
        .chain(back.iter().flat_map(Undo::importers))
        .map(|path| root.join(path))
        .chain(moves.iter().map(|m| m.path.clone()))
        .map(backup)
        .collect::<Result<Vec<_>, _>>()?;
    let outcome = back
        .as_ref()
        .map_or(Ok(()), |b| b.make(root))
        .map_err(|e| UpgradeError(e.to_string()))
        .and_then(|()| {
            move_pins_and_refresh_mise(root, config, to, &checksum, &moves, &unset, deps)
        });
    let locked = outcome.map_err(|error| put_back(root, back.as_ref(), &saved, error))?;
    // The lock is let go before the new runner renders, so its own render can take it.
    drop(lock);
    if opts.no_render {
        return Ok(report(None, false, &locked));
    }
    let (code, locked) = render_and_lock(root, config, locked, deps)?;
    Ok(report(Some(code), false, &locked))
}

/// The config file `upgrade` works on: the one `--config` names, after refusing the pre-0.2.0 name, or the one config in
/// the root (`scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl`, ADR-0062).
fn config_name<'a>(root: &Path, opts: &'a UpgradeOptions) -> Result<&'a str, UpgradeError> {
    if let Some(config) = opts.config.as_deref() {
        refuse_old_name(&root.join(config)).map_err(|e| UpgradeError(e.to_string()))?;
        return Ok(config);
    }
    crate::layout::find_config(root).map_err(|e| UpgradeError(e.to_string()))
}

/// Whether `to` is older or newer than `from`. Refuses the version already pinned, and an older one without `--force`.
fn check_direction(to: &str, from: &str, force: bool) -> Result<Ordering, UpgradeError> {
    match compare_semver(to, from).map_err(|e| UpgradeError(e.to_string()))? {
        Ordering::Equal => Err(UpgradeError(format!("already at {to}"))),
        Ordering::Less if !force => Err(UpgradeError(format!(
            "{to} is older than {from}, which is pinned now (use --force to go back)"
        ))),
        direction => Ok(direction),
    }
}

/// The contract of the package a downgrade leaves, read while the pins still name it: the older package does not know its moves
/// (ADR-0074). One that cannot be read is a warning, and no file is moved back.
fn pinned_contract(
    root: &Path,
    config: &str,
    deps: &dyn Deps,
    warnings: &mut Vec<String>,
) -> Option<Contract> {
    match deps.contract(&root.join(config), root) {
        Ok(contract) => Some(contract),
        Err(message) => {
            warnings.push(format!(
                "the config could not be read, so no moved file was put back: {message}"
            ));
            None
        }
    }
}

/// Renders with the runner the pins now name, through `mise x`, and returns its exit code.
fn render_with_new_runner(root: &Path, config: &str, deps: &dyn Deps) -> Result<i32, UpgradeError> {
    let root_text = root.display().to_string();
    let render = [
        "mise",
        "x",
        "--",
        "pantheon-scaffold",
        "render",
        config,
        "--root",
        root_text.as_str(),
    ];
    deps.exec(&render, root).map_err(|e| {
        UpgradeError(format!(
            "the pins are updated, but the render could not be started ({e})"
        ))
    })
}

/// Renders with the new runner, then locks again if that changed `.mise.toml`: the render writes the new release's tools there,
/// after the first lock was made (#1094). Returns the render's exit code and the warnings of the lock that now stands.
fn render_and_lock(
    root: &Path,
    config: &str,
    locked: Vec<String>,
    deps: &dyn Deps,
) -> Result<(i32, Vec<String>), UpgradeError> {
    let before = std::fs::read(root.join(MISE_CONFIG)).ok();
    let code = render_with_new_runner(root, config, deps)?;
    if std::fs::read(root.join(MISE_CONFIG)).ok() == before {
        return Ok((code, locked));
    }
    Ok((code, lock_rendered_tools(root, deps)?))
}

/// An option whose default changed and that the config leaves unset: the notice to show and the line that keeps the old
/// behaviour, with the function that writes it into the config text.
#[derive(Debug, Clone, Copy)]
struct UnsetOption {
    notice: &'static str,
    line: &'static str,
    pin: fn(&str) -> Option<String>,
}

/// The options with a changed default that `config_text` leaves unset, in the order their lines are written:
/// `releaseAutomerge` always, `dependencyDashboard` where the repository renders Renovate.
fn unset_options(root: &Path, config_text: &str) -> Vec<UnsetOption> {
    let automerge = release_automerge::notice_if_unset(config_text).map(|notice| UnsetOption {
        notice,
        line: release_automerge::OLD_LINE,
        pin: release_automerge::pinned,
    });
    let dashboard = dependency_dashboard::notice_if_unset(
        config_text,
        dependency_dashboard::renders_renovate(root),
    )
    .map(|notice| UnsetOption {
        notice,
        line: dependency_dashboard::OLD_LINE,
        pin: dependency_dashboard::pinned,
    });
    [automerge, dashboard].into_iter().flatten().collect()
}

/// Writes the pins, runs `mise install` and `mise lock`, checks what the lock recorded, and records the new `.mise.toml` in
/// the manifest. Any failure is an error for the caller to undo. Returns the warnings the lock gives: for a repository that locks
/// `windows-x64`, one for each tool the lock has no Windows asset for.
fn move_pins_and_refresh_mise(
    root: &Path,
    config: &str,
    version: &str,
    checksum: &str,
    presets: &[PresetMove],
    unset: &[UnsetOption],
    deps: &dyn Deps,
) -> Result<Vec<String>, UpgradeError> {
    // The package owns .mise.toml when it renders it, so the pin edit below must not look like a hand edit to the render that follows.
    let seal = sealed_mise(root)?;
    write_pins(root, config, &NewPins { version, checksum })?;
    if !unset.is_empty() {
        let path = root.join(config);
        let mut text =
            std::fs::read_to_string(&path).map_err(|e| UpgradeError(format!("{config}: {e}")))?;
        for u in unset {
            if let Some(pinned) = (u.pin)(&text) {
                text = pinned;
            }
        }
        crate::atomic::write(&path, text).map_err(|e| UpgradeError(format!("{config}: {e}")))?;
    }
    for m in presets {
        crate::atomic::write(&m.path, &m.text)
            .map_err(|e| UpgradeError(format!("{}: {e}", m.shown)))?;
    }
    // The config and its Presets are evaluated as they now read, before mise does anything. A Preset that the new package no longer
    // fits (a workflow or job it names is gone) fails here with the message of its helper, and the caller puts every file back.
    deps.evaluate(&root.join(config), root).map_err(|message| {
        UpgradeError(format!(
            "{config} does not evaluate with {version}, so nothing was changed:\n{}",
            message.trim_end()
        ))
    })?;
    for step in ["install", "lock"] {
        mise_step(root, step, deps).map_err(|cause| {
            UpgradeError(format!("{cause}, the pins and the lock file were put back"))
        })?;
    }
    let lock_text = read_lock(root)?;
    let problems = check_runner_lock(&lock_text);
    if !problems.is_empty() {
        return Err(UpgradeError(format!(
            "mise lock recorded the wrong runner for some platforms, so the pins and the lock file were put back:\n  {}\n{LIMIT_PLATFORMS}",
            problems.join("\n  ")
        )));
    }
    if let Some(seal) = seal {
        record_seal(root, seal)?;
    }
    Ok(windows_warnings(&lock_text))
}

/// How to stop mise locking a platform the runner is not built for.
const LIMIT_PLATFORMS: &str = "Limit the platforms in .mise.toml: [settings] lockfile_platforms = [\"linux-x64\", \"linux-arm64\", \"macos-arm64\"] (and \"windows-x64\" with options.windows)";

/// Runs `mise <step>`. The error says what went wrong, and the caller adds what became of the files.
fn mise_step(root: &Path, step: &str, deps: &dyn Deps) -> Result<(), String> {
    match deps.exec(&["mise", step], root) {
        Ok(0) => Ok(()),
        Ok(code) => Err(format!("mise {step} failed (exit {code})")),
        Err(e) => Err(format!("mise {step} could not be started ({e})")),
    }
}

/// The text of `mise.lock`, empty when there is none. mise locks every platform it knows unless told which, and for one with no
/// runner it picks whatever asset it can, so the caller checks what the text records.
fn read_lock(root: &Path) -> Result<String, UpgradeError> {
    let lock_path = root.join("mise.lock");
    if !lock_path.exists() {
        return Ok(String::new());
    }
    let text = std::fs::read(&lock_path).map_err(|e| UpgradeError(format!("mise.lock: {e}")))?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Locks again after a render that changed `.mise.toml`, so a tool the new release adds is in `mise.lock`. Nothing is put back:
/// the files are rendered, so a failure says what is left to do. Returns the warnings of the new lock.
fn lock_rendered_tools(root: &Path, deps: &dyn Deps) -> Result<Vec<String>, UpgradeError> {
    mise_step(root, "lock", deps).map_err(|cause| {
        UpgradeError(format!(
            "the upgrade is rendered, but {cause}, so mise.lock may miss a tool: run `mise lock` and commit mise.lock"
        ))
    })?;
    let lock_text = read_lock(root)?;
    let problems = check_runner_lock(&lock_text);
    if !problems.is_empty() {
        return Err(UpgradeError(format!(
            "the upgrade is rendered, but mise lock recorded the wrong runner for some platforms:\n  {}\n{LIMIT_PLATFORMS}",
            problems.join("\n  ")
        )));
    }
    Ok(windows_warnings(&lock_text))
}

/// A repository that locks `windows-x64` (`options.windows`) can install on Windows only the tools the lock has a Windows asset for, so
/// each of the others is named, with the way out.
fn windows_warnings(lock_text: &str) -> Vec<String> {
    if !lock_text.contains(&format!("\"platforms.{WINDOWS_PLATFORM}\"")) {
        return Vec::new();
    }
    tools_without_platform(lock_text, WINDOWS_PLATFORM)
        .into_iter()
        .map(|tool| {
            format!(
                "mise.lock has no {WINDOWS_PLATFORM} asset for {tool}, so a Windows machine cannot install it through this lock: install {tool} there by hand, or remove options.windows to lock the other three platforms only"
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{ContractFile, FileMove};
    use crate::manifest::{Manifest, ManifestEntry, serialise_manifest, sha256};
    use crate::pins::RUNNER_TOOL;
    use crate::testutil::{commit_all, contract_of, get, git, git_repo, has, put, seed, settle};
    use std::cell::RefCell;
    use std::collections::HashMap;

    fn h(c: char) -> String {
        c.to_string().repeat(64)
    }

    const BASE: &str = "https://example.test/releases/download";

    fn amends(v: &str, sum: &str) -> String {
        format!(
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}::sha256:{sum}#/Config.pkl\"\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; releaseAutomerge = \"variable\" }}\n"
        )
    }

    fn amends_without_automerge(v: &str, sum: &str) -> String {
        format!(
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}::sha256:{sum}#/Config.pkl\"\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\" }}\n"
        )
    }

    fn mise(v: &str) -> String {
        format!("[tools]\nbun = \"1.4.2\"\n\"{RUNNER_TOOL}\" = \"{v}\"\n")
    }

    fn repo(v: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "scaffold.pkl", &amends(v, &h('a')));
        put(dir.path(), MISE_CONFIG, &mise(v));
        put(dir.path(), "mise.lock", "# lock for 0.1.0\n");
        dir
    }

    /// What a fake runs when a command is "executed": a test uses it to make mise do something to the repository.
    type OnExec = Box<dyn Fn(&str)>;

    /// Fakes for the three things upgrade reaches outside the repository for: the checksums download, the attestation check
    /// and mise.
    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<String>>,
        verified: RefCell<Vec<String>>,
        text: Option<String>,
        fail_fetch: bool,
        fail_verify: bool,
        exits: HashMap<String, i32>,
        cannot_start: Option<String>,
        on_exec: Option<OnExec>,
        /// What evaluating the config answers: nothing is wrong unless this holds pkl's message.
        evaluate_error: Option<String>,
        /// The file each evaluation was asked about, with its text at that moment.
        evaluated: RefCell<Vec<(std::path::PathBuf, String)>>,
        /// The folder the last evaluation was told to run in.
        evaluated_in: RefCell<Option<PathBuf>>,
        /// What a test wants to see of the repository at the moment of each evaluation.
        look: Option<Box<dyn Fn() -> String>>,
        looked: RefCell<Vec<String>>,
        /// The moves the pinned package lists.
        moves: Vec<FileMove>,
        /// The files the pinned package renders.
        files: Vec<ContractFile>,
        /// The config cannot be read for its moves.
        unreadable: bool,
    }

    impl Deps for Fake {
        fn fetch_text(&self, url: &str) -> Result<String, String> {
            self.calls.borrow_mut().push(format!("fetch {url}"));
            if self.fail_fetch {
                return Err("HTTP 404".to_owned());
            }
            Ok(self.text.clone().unwrap_or_else(|| {
                format!(
                    "{}  pantheon-scaffold@0.2.0\n{}  runner-linux-x64\n",
                    h('c'),
                    h('d')
                )
            }))
        }

        fn verify_attestation(&self, file: &Path, signer: &ReleaseSigner) -> Result<(), String> {
            self.calls
                .borrow_mut()
                .push(format!("verify {} {}", signer.repo(), signer.tag()));
            self.verified
                .borrow_mut()
                .push(std::fs::read_to_string(file).unwrap());
            if self.fail_verify {
                Err("no valid attestation".to_owned())
            } else {
                Ok(())
            }
        }

        fn exec(&self, cmd: &[&str], _cwd: &Path) -> Result<i32, String> {
            let line = cmd.join(" ");
            self.calls.borrow_mut().push(format!("exec {line}"));
            if let Some(on_exec) = &self.on_exec {
                on_exec(&line);
            }
            if self.cannot_start.as_deref() == Some(line.as_str()) {
                return Err("No such file or directory".to_owned());
            }
            Ok(self.exits.get(&line).copied().unwrap_or(0))
        }

        fn evaluate(&self, config: &Path, root: &Path) -> Result<(), String> {
            *self.evaluated_in.borrow_mut() = Some(root.to_owned());
            self.calls.borrow_mut().push(format!(
                "evaluate {}",
                config.file_name().unwrap().to_string_lossy()
            ));
            self.evaluated
                .borrow_mut()
                .push((config.to_owned(), std::fs::read_to_string(config).unwrap()));
            if let Some(look) = &self.look {
                self.looked.borrow_mut().push(look());
            }
            self.evaluate_error.clone().map_or(Ok(()), Err)
        }

        fn contract(&self, _: &Path, _: &Path) -> Result<Contract, String> {
            self.calls.borrow_mut().push("contract".to_owned());
            if self.unreadable {
                return Err("pkl said no".to_owned());
            }
            let mut contract = contract_of(self.files.clone());
            contract.moves = Some(self.moves.clone());
            Ok(contract)
        }
    }

    fn fake() -> Fake {
        Fake::default()
    }

    fn with_text(text: &str) -> Fake {
        Fake {
            text: Some(text.to_owned()),
            ..Fake::default()
        }
    }

    fn failing(command: &str) -> Fake {
        Fake {
            exits: HashMap::from([(command.to_owned(), 1)]),
            ..Fake::default()
        }
    }

    fn snapshot(root: &Path) -> (String, String, String) {
        (
            get(root, "scaffold.pkl"),
            get(root, MISE_CONFIG),
            get(root, "mise.lock"),
        )
    }

    fn opts() -> UpgradeOptions {
        UpgradeOptions {
            base_url: Some(BASE.to_owned()),
            lock: LockOptions {
                ci: false,
                ..LockOptions::default()
            },
            ..UpgradeOptions::default()
        }
    }

    fn run(root: &Path, f: &Fake, version: &str) -> Result<UpgradeReport, UpgradeError> {
        upgrade(root, version, &opts(), f)
    }

    fn run_with(
        root: &Path,
        f: &Fake,
        version: &str,
        o: UpgradeOptions,
    ) -> Result<UpgradeReport, UpgradeError> {
        upgrade(
            root,
            version,
            &UpgradeOptions {
                base_url: Some(BASE.to_owned()),
                ..o
            },
            f,
        )
    }

    fn calls(f: &Fake) -> Vec<String> {
        f.calls.borrow().clone()
    }

    fn render_line(root: &Path, config: &str) -> String {
        format!(
            "mise x -- pantheon-scaffold render {config} --root {}",
            root.display()
        )
    }

    #[test]
    fn upgrade_adds_release_automerge_variable_to_an_options_block_that_leaves_it_unset_and_reports_it()
     {
        let dir = repo("0.1.0");
        put(
            dir.path(),
            "scaffold.pkl",
            &amends_without_automerge("0.1.0", &h('a')),
        );
        let f = fake();
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(
            get(dir.path(), "scaffold.pkl"),
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.2.0/pantheon-scaffold@0.2.0::sha256:{}#/Config.pkl\"\n\noptions { ecosystem = \"rust\"; toolchain = \"1.96.1\"; releaseAutomerge = \"variable\" }\n".replace("{}", &h('c'))
        );
        assert_eq!(f.evaluated.borrow()[0].1, get(dir.path(), "scaffold.pkl"));
        assert!(
            r.changes
                .contains(&"scaffold.pkl: added releaseAutomerge = \"variable\"".to_owned()),
            "{:?}",
            r.changes
        );
        assert_eq!(r.warnings, [crate::release_automerge::NOTICE.to_owned()]);
        assert_eq!(r.refusal, None);
    }

    #[test]
    fn upgrade_adds_an_options_block_when_the_config_has_none() {
        let dir = repo("0.1.0");
        let amends_only = format!(
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0::sha256:{}#/Config.pkl\"\n",
            h('a')
        );
        put(dir.path(), "scaffold.pkl", &amends_only);
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(
            get(dir.path(), "scaffold.pkl"),
            format!(
                "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.2.0/pantheon-scaffold@0.2.0::sha256:{}#/Config.pkl\"\n\noptions {{\n  releaseAutomerge = \"variable\"\n}}\n",
                h('c')
            )
        );
        assert!(
            r.changes
                .contains(&"scaffold.pkl: added releaseAutomerge = \"variable\"".to_owned())
        );
    }

    #[test]
    fn an_explicit_release_automerge_is_left_alone_and_does_not_warn() {
        let dir = repo("0.1.0");
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(get(dir.path(), "scaffold.pkl"), amends("0.2.0", &h('c')));
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(r.refusal, None);
        assert_eq!(r.changes.len(), 2, "{:?}", r.changes);
    }

    /// The config of [`amends`] with a runner version of its own.
    fn amends_with_runner(v: &str, sum: &str, runner: &str) -> String {
        amends(v, sum).replace(
            "options { ",
            &format!("options {{ runnerVersion = {runner}; "),
        )
    }

    #[test]
    fn a_runner_version_in_the_config_moves_before_the_config_is_evaluated_and_is_reported() {
        let dir = repo("0.1.0");
        put(
            dir.path(),
            "scaffold.pkl",
            &amends_with_runner("0.1.0", &h('a'), "\"0.0.9\""),
        );
        let f = fake();
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        let moved = amends_with_runner("0.2.0", &h('c'), "\"0.2.0\"");
        assert_eq!(get(dir.path(), "scaffold.pkl"), moved);
        assert_eq!(f.evaluated.borrow()[0].1, moved);
        assert_eq!(
            r.changes[1..],
            [
                "scaffold.pkl: runnerVersion 0.0.9 -> 0.2.0".to_owned(),
                format!("{MISE_CONFIG}: {RUNNER_TOOL} 0.1.0 -> 0.2.0"),
            ]
        );
    }

    #[test]
    fn a_runner_version_already_at_the_new_version_is_not_reported() {
        let dir = repo("0.1.0");
        let config = amends_with_runner("0.1.0", &h('a'), "\"0.2.0\"");
        put(dir.path(), "scaffold.pkl", &config);
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(r.changes.len(), 2, "{:?}", r.changes);
    }

    #[test]
    fn a_runner_version_that_is_an_expression_stops_the_upgrade_before_anything_is_fetched() {
        let dir = repo("0.1.0");
        let config = amends_with_runner("0.1.0", &h('a'), "read(\"env:RUNNER\")");
        put(dir.path(), "scaffold.pkl", &config);
        let before = snapshot(dir.path());
        let f = fake();
        let error = run(dir.path(), &f, "0.2.0").unwrap_err().0;
        assert!(
            error.starts_with("scaffold.pkl:3: runnerVersion is an expression"),
            "{error}"
        );
        assert!(calls(&f).is_empty(), "{:?}", calls(&f));
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn a_strict_upgrade_refuses_an_unset_option_before_fetching_or_writing_anything() {
        let dir = repo("0.1.0");
        put(
            dir.path(),
            "scaffold.pkl",
            &amends_without_automerge("0.1.0", &h('a')),
        );
        let before = snapshot(dir.path());
        let f = fake();
        let o = UpgradeOptions {
            strict: true,
            ..opts()
        };
        let r = run_with(dir.path(), &f, "0.2.0", o).unwrap();
        assert_eq!(
            (r.refusal.as_deref(), r.warnings.is_empty()),
            (Some(crate::release_automerge::NOTICE), true)
        );
        assert!(r.changes.is_empty());
        assert!(calls(&f).is_empty(), "{:?}", calls(&f));
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn a_strict_upgrade_with_an_explicit_release_automerge_proceeds() {
        let dir = repo("0.1.0");
        let f = fake();
        let o = UpgradeOptions {
            strict: true,
            ..opts()
        };
        let r = run_with(dir.path(), &f, "0.2.0", o).unwrap();
        assert_eq!(r.refusal, None);
        assert_eq!(r.render_exit, Some(0));
        assert_eq!(r.changes.len(), 2, "{:?}", r.changes);
        assert_eq!(get(dir.path(), "scaffold.pkl"), amends("0.2.0", &h('c')));
    }

    fn with_renovate(dir: &tempfile::TempDir) {
        put(dir.path(), crate::renovate_move::RENDERED, "{}\n");
    }

    #[test]
    fn upgrade_adds_dependency_dashboard_false_where_renovate_renders_and_reports_it() {
        let dir = repo("0.1.0");
        with_renovate(&dir);
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(
            get(dir.path(), "scaffold.pkl"),
            amends("0.2.0", &h('c')).replace(
                "releaseAutomerge = \"variable\" }",
                "releaseAutomerge = \"variable\"; dependencyDashboard = false }"
            )
        );
        assert!(
            r.changes
                .contains(&"scaffold.pkl: added dependencyDashboard = false".to_owned()),
            "{:?}",
            r.changes
        );
        assert_eq!(r.warnings, [crate::dependency_dashboard::NOTICE.to_owned()]);
        assert_eq!(r.refusal, None);
    }

    #[test]
    fn both_unset_options_are_added_and_both_notices_are_shown() {
        let dir = repo("0.1.0");
        with_renovate(&dir);
        put(
            dir.path(),
            "scaffold.pkl",
            &amends_without_automerge("0.1.0", &h('a')),
        );
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        let config = get(dir.path(), "scaffold.pkl");
        assert!(
            config.contains("releaseAutomerge = \"variable\"; dependencyDashboard = false }"),
            "{config}"
        );
        assert_eq!(
            r.warnings,
            [
                crate::release_automerge::NOTICE.to_owned(),
                crate::dependency_dashboard::NOTICE.to_owned()
            ]
        );
    }

    #[test]
    fn a_repository_that_does_not_render_renovate_gets_no_dashboard_line_or_notice() {
        let dir = repo("0.1.0");
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert!(!get(dir.path(), "scaffold.pkl").contains("dependencyDashboard"));
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn an_explicit_dependency_dashboard_is_left_alone() {
        let dir = repo("0.1.0");
        with_renovate(&dir);
        let set =
            |v: &str, sum: &str| amends(v, sum).replace("\" }", "\"; dependencyDashboard = true }");
        put(dir.path(), "scaffold.pkl", &set("0.1.0", &h('a')));
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(get(dir.path(), "scaffold.pkl"), set("0.2.0", &h('c')));
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(r.changes.len(), 2, "{:?}", r.changes);
    }

    #[test]
    fn a_strict_upgrade_refuses_an_unset_dependency_dashboard_where_renovate_renders() {
        let dir = repo("0.1.0");
        with_renovate(&dir);
        let before = snapshot(dir.path());
        let f = fake();
        let o = UpgradeOptions {
            strict: true,
            ..opts()
        };
        let r = run_with(dir.path(), &f, "0.2.0", o).unwrap();
        assert_eq!(
            r.refusal.as_deref(),
            Some(crate::dependency_dashboard::NOTICE)
        );
        assert!(r.changes.is_empty());
        assert!(calls(&f).is_empty(), "{:?}", calls(&f));
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn a_dry_run_lists_the_added_release_automerge_and_warns_without_writing() {
        let dir = repo("0.1.0");
        put(
            dir.path(),
            "scaffold.pkl",
            &amends_without_automerge("0.1.0", &h('a')),
        );
        let before = snapshot(dir.path());
        let o = UpgradeOptions {
            dry_run: true,
            ..opts()
        };
        let r = run_with(dir.path(), &fake(), "0.2.0", o).unwrap();
        assert!(
            r.changes
                .contains(&"scaffold.pkl: added releaseAutomerge = \"variable\"".to_owned()),
            "{:?}",
            r.changes
        );
        assert_eq!(r.warnings, [crate::release_automerge::NOTICE.to_owned()]);
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn upgrade_rewrites_the_pins_refreshes_mise_and_re_renders_with_the_new_runner_in_that_order() {
        let dir = repo("0.1.0");
        let f = fake();
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(get(dir.path(), "scaffold.pkl"), amends("0.2.0", &h('c')));
        assert_eq!(get(dir.path(), MISE_CONFIG), mise("0.2.0"));
        assert_eq!(
            calls(&f),
            [
                format!("fetch {BASE}/v0.2.0/checksums.txt"),
                "verify pantheon-org/pantheon-scaffold v0.2.0".to_owned(),
                "evaluate scaffold.pkl".to_owned(),
                "exec mise install".to_owned(),
                "exec mise lock".to_owned(),
                format!("exec {}", render_line(dir.path(), "scaffold.pkl")),
            ]
        );
        assert_eq!(
            (r.from.as_str(), r.to.as_str(), r.dry_run, r.render_exit),
            ("0.1.0", "0.2.0", false, Some(0))
        );
    }

    fn preset_text(v: &str, sum: &str) -> String {
        format!(
            "import \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}::sha256:{sum}#/Config.pkl\"\n\nfunction apply(w) = w\n"
        )
    }

    /// A repository whose Presets import the package at the old version.
    fn repo_with_presets(v: &str) -> tempfile::TempDir {
        let dir = repo(v);
        put(dir.path(), "presets/ci.pkl", &preset_text(v, &h('a')));
        put(
            dir.path(),
            "presets/deep/more.pkl",
            &preset_text(v, &h('a')),
        );
        dir
    }

    // The config and its Presets are evaluated as they read after the pins move, before mise runs, so a Preset that no longer fits is
    // found while every file can still be put back.
    #[test]
    fn the_config_is_evaluated_as_it_now_reads_after_the_pins_are_written() {
        let dir = repo("0.1.0");
        let f = fake();
        run(dir.path(), &f, "0.2.0").unwrap();
        let evaluated = f.evaluated.borrow();
        assert_eq!(evaluated.len(), 1);
        assert_eq!(evaluated[0].0, dir.path().join("scaffold.pkl"));
        assert_eq!(evaluated[0].1, amends("0.2.0", &h('c')));
        assert!(!has(dir.path(), "pantheon.upgrade-check.pkl"));
    }

    #[test]
    fn the_imports_of_the_package_in_the_presets_have_moved_by_the_time_the_config_is_evaluated() {
        let dir = repo_with_presets("0.1.0");
        let root = dir.path().to_owned();
        let f = Fake {
            look: Some(Box::new(move || {
                format!(
                    "{}|{}",
                    get(&root, "presets/ci.pkl"),
                    get(&root, "presets/deep/more.pkl")
                )
            })),
            ..fake()
        };
        run(dir.path(), &f, "0.2.0").unwrap();
        let moved = preset_text("0.2.0", &h('c'));
        assert_eq!(*f.looked.borrow(), [format!("{moved}|{moved}")]);
        assert_eq!(get(dir.path(), "presets/ci.pkl"), moved);
        assert_eq!(get(dir.path(), "presets/deep/more.pkl"), moved);
    }

    #[test]
    fn a_config_that_does_not_evaluate_puts_the_config_and_every_preset_back_before_mise_runs() {
        let dir = repo_with_presets("0.1.0");
        let before = (
            snapshot(dir.path()),
            get(dir.path(), "presets/ci.pkl"),
            get(dir.path(), "presets/deep/more.pkl"),
        );
        let f = Fake {
            evaluate_error: Some(
                "preset: job \"build\" does not exist in workflow \"Rust CI\". Jobs: build-test"
                    .to_owned(),
            ),
            ..fake()
        };
        let error = run(dir.path(), &f, "0.2.0").unwrap_err().0;
        assert_eq!(
            error,
            "scaffold.pkl does not evaluate with 0.2.0, so nothing was changed:\npreset: job \"build\" does not exist in workflow \"Rust CI\". Jobs: build-test"
        );
        assert_eq!(
            (
                snapshot(dir.path()),
                get(dir.path(), "presets/ci.pkl"),
                get(dir.path(), "presets/deep/more.pkl")
            ),
            before
        );
        assert!(
            !calls(&f).iter().any(|c| c.starts_with("exec ")),
            "{:?}",
            calls(&f)
        );
        assert!(!has(dir.path(), ".pkl-gen/lock"));
    }

    #[test]
    fn a_failure_of_mise_puts_the_presets_back_too() {
        let dir = repo_with_presets("0.1.0");
        let before = get(dir.path(), "presets/ci.pkl");
        assert!(run(dir.path(), &failing("mise install"), "0.2.0").is_err());
        assert_eq!(get(dir.path(), "presets/ci.pkl"), before);
        assert_eq!(get(dir.path(), "presets/deep/more.pkl"), before);
    }

    #[test]
    fn a_preset_that_imports_nothing_from_the_package_or_is_already_there_is_left_alone_and_not_reported()
     {
        let dir = repo("0.1.0");
        put(dir.path(), "presets/plain.pkl", "function apply(w) = w\n");
        put(
            dir.path(),
            "presets/current.pkl",
            &preset_text("0.2.0", &h('c')),
        );
        put(dir.path(), "presets/notes.md", "# notes\n");
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(r.changes.len(), 2, "{:?}", r.changes);
        assert_eq!(
            get(dir.path(), "presets/plain.pkl"),
            "function apply(w) = w\n"
        );
        assert_eq!(
            get(dir.path(), "presets/current.pkl"),
            preset_text("0.2.0", &h('c'))
        );
    }

    #[test]
    fn the_report_lists_each_preset_that_moves_with_its_number_of_imports_after_the_config_and_mise()
     {
        let dir = repo("0.1.0");
        put(
            dir.path(),
            "presets/b.pkl",
            &format!(
                "{}{}",
                preset_text("0.1.0", &h('a')),
                preset_text("0.1.0", &h('a'))
            ),
        );
        put(dir.path(), "presets/a.pkl", &preset_text("0.1.0", &h('a')));
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(
            r.changes[2..],
            [
                "presets/a.pkl: 1 import of the package",
                "presets/b.pkl: 2 imports of the package"
            ]
        );
    }

    #[test]
    fn a_dry_run_lists_the_presets_it_would_move_and_writes_nothing_and_evaluates_nothing() {
        let dir = repo_with_presets("0.1.0");
        let before = (snapshot(dir.path()), get(dir.path(), "presets/ci.pkl"));
        let f = fake();
        let dry = UpgradeOptions {
            dry_run: true,
            ..opts()
        };
        let r = run_with(dir.path(), &f, "0.2.0", dry).unwrap();
        assert!(
            r.changes
                .contains(&"presets/ci.pkl: 1 import of the package".to_owned())
        );
        assert!(
            r.changes
                .contains(&"presets/deep/more.pkl: 1 import of the package".to_owned())
        );
        assert!(f.evaluated.borrow().is_empty());
        assert_eq!(
            (snapshot(dir.path()), get(dir.path(), "presets/ci.pkl")),
            before
        );
    }

    #[test]
    fn nothing_is_evaluated_when_the_release_cannot_be_verified() {
        let dir = repo("0.1.0");
        let f = Fake {
            fail_verify: true,
            ..fake()
        };
        assert!(run(dir.path(), &f, "0.2.0").is_err());
        assert!(f.evaluated.borrow().is_empty());
    }

    #[test]
    fn the_presets_under_scaffold_presets_move_with_a_root_config() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "scaffold.pkl", &amends("0.1.0", &h('a')));
        put(
            dir.path(),
            ".scaffold/presets/ci.pkl",
            &preset_text("0.1.0", &h('a')),
        );
        put(dir.path(), MISE_CONFIG, &mise("0.1.0"));
        put(dir.path(), "mise.lock", "# lock\n");
        let f = fake();
        let r = run_with(dir.path(), &f, "0.2.0", opts()).unwrap();
        assert_eq!(
            get(dir.path(), ".scaffold/presets/ci.pkl"),
            preset_text("0.2.0", &h('c'))
        );
        assert!(
            r.changes
                .contains(&".scaffold/presets/ci.pkl: 1 import of the package".to_owned())
        );
    }

    #[test]
    fn a_config_in_a_folder_moves_the_presets_next_to_it_and_is_evaluated_where_it_is() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "conf/scaffold.pkl", &amends("0.1.0", &h('a')));
        put(
            dir.path(),
            "conf/presets/ci.pkl",
            &preset_text("0.1.0", &h('a')),
        );
        put(
            dir.path(),
            "presets/elsewhere.pkl",
            &preset_text("0.1.0", &h('a')),
        );
        put(dir.path(), MISE_CONFIG, &mise("0.1.0"));
        put(dir.path(), "mise.lock", "# lock\n");
        let f = fake();
        let o = UpgradeOptions {
            config: Some("conf/scaffold.pkl".to_owned()),
            ..opts()
        };
        let r = run_with(dir.path(), &f, "0.2.0", o).unwrap();
        assert_eq!(
            f.evaluated.borrow()[0].0,
            dir.path().join("conf/scaffold.pkl")
        );
        assert_eq!(f.evaluated_in.borrow().as_deref(), Some(dir.path()));
        assert_eq!(
            get(dir.path(), "conf/presets/ci.pkl"),
            preset_text("0.2.0", &h('c'))
        );
        assert_eq!(
            get(dir.path(), "presets/elsewhere.pkl"),
            preset_text("0.1.0", &h('a')),
            "a folder of another config is not this config's"
        );
        assert!(
            r.changes
                .contains(&"conf/presets/ci.pkl: 1 import of the package".to_owned())
        );
    }

    #[test]
    fn a_preset_that_cannot_be_read_stops_the_upgrade_before_anything_is_written() {
        let dir = repo("0.1.0");
        let before = snapshot(dir.path());
        std::fs::create_dir_all(dir.path().join("presets")).unwrap();
        std::fs::write(dir.path().join("presets/bad.pkl"), [0xff, 0xfe, 0x00]).unwrap();
        let f = fake();
        let error = run(dir.path(), &f, "0.2.0").unwrap_err().0;
        assert!(
            error.starts_with("presets/bad.pkl could not be read: "),
            "{error}"
        );
        assert_eq!(snapshot(dir.path()), before);
        assert!(f.evaluated.borrow().is_empty());
    }

    #[test]
    fn the_report_lists_what_changed() {
        let dir = repo("0.1.0");
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(
            r.changes,
            [
                format!(
                    "scaffold.pkl: 0.1.0 -> 0.2.0, checksum {}...",
                    &h('c')[..12]
                ),
                format!("{MISE_CONFIG}: {RUNNER_TOOL} 0.1.0 -> 0.2.0"),
            ]
        );
    }

    #[test]
    fn the_attestation_is_checked_on_the_exact_text_that_was_downloaded_before_any_file_is_touched()
    {
        let dir = repo("0.1.0");
        let f = Fake {
            fail_verify: true,
            ..fake()
        };
        let before = snapshot(dir.path());
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert_eq!(
            message,
            format!(
                "attestation check failed for {BASE}/v0.2.0/checksums.txt: no valid attestation"
            )
        );
        assert!(f.verified.borrow()[0].contains(&format!("{}  pantheon-scaffold@0.2.0", h('c'))));
        assert_eq!(snapshot(dir.path()), before);
        assert!(!calls(&f).iter().any(|c| c.starts_with("exec")));
    }

    #[test]
    fn the_downloaded_file_is_removed_after_the_check_whether_it_passed_or_not() {
        for fail in [false, true] {
            let dir = repo("0.1.0");
            let seen = std::rc::Rc::new(RefCell::new(None));
            struct Spy(std::rc::Rc<RefCell<Option<std::path::PathBuf>>>, bool);
            impl Deps for Spy {
                fn fetch_text(&self, _: &str) -> Result<String, String> {
                    Ok(format!("{}  pantheon-scaffold@0.2.0\n", "c".repeat(64)))
                }
                fn verify_attestation(&self, file: &Path, _: &ReleaseSigner) -> Result<(), String> {
                    *self.0.borrow_mut() = Some(file.to_owned());
                    if self.1 {
                        Err("bad".to_owned())
                    } else {
                        Ok(())
                    }
                }
                fn exec(&self, _: &[&str], _: &Path) -> Result<i32, String> {
                    Ok(0)
                }
                fn evaluate(&self, _: &Path, _: &Path) -> Result<(), String> {
                    Ok(())
                }
                fn contract(&self, _: &Path, _: &Path) -> Result<Contract, String> {
                    Err("an upgrade does not read it".to_owned())
                }
            }
            let _ = upgrade(dir.path(), "0.2.0", &opts(), &Spy(seen.clone(), fail));
            let file = seen.borrow().clone().expect("the check ran");
            assert!(file.ends_with("checksums.txt"));
            assert!(!file.exists(), "the file is still there (fail = {fail})");
            assert!(
                !file.parent().unwrap().exists(),
                "the folder is still there (fail = {fail})"
            );
        }
    }

    #[test]
    fn a_checksum_for_the_package_that_is_missing_repeated_or_malformed_stops_the_upgrade_with_nothing_written()
     {
        let texts = [
            format!("{}  runner-linux-x64\n", h('d')),
            format!(
                "{}  pantheon-scaffold@0.2.0\n{}  pantheon-scaffold@0.2.0\n",
                h('c'),
                h('e')
            ),
            "garbage\n".to_owned(),
        ];
        for text in texts {
            let dir = repo("0.1.0");
            let before = snapshot(dir.path());
            assert!(run(dir.path(), &with_text(&text), "0.2.0").is_err());
            assert_eq!(snapshot(dir.path()), before);
        }
    }

    #[test]
    fn a_checksum_problem_names_the_file_and_the_cause() {
        let dir = repo("0.1.0");
        let message = run(
            dir.path(),
            &with_text(&format!("{}  other\n", h('d'))),
            "0.2.0",
        )
        .unwrap_err()
        .to_string();
        assert_eq!(
            message,
            "no checksum for pantheon-scaffold@0.2.0 in the release's checksums file"
        );
    }

    #[test]
    fn a_download_that_fails_stops_the_upgrade_closed() {
        let dir = repo("0.1.0");
        let before = snapshot(dir.path());
        let f = Fake {
            fail_fetch: true,
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert_eq!(
            message,
            format!("could not fetch {BASE}/v0.2.0/checksums.txt: HTTP 404")
        );
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn when_mise_install_fails_every_file_is_put_back_exactly_as_it_was() {
        let dir = repo("0.1.0");
        let before = snapshot(dir.path());
        let message = run(dir.path(), &failing("mise install"), "0.2.0")
            .unwrap_err()
            .to_string();
        assert_eq!(
            message,
            "mise install failed (exit 1), the pins and the lock file were put back"
        );
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn when_mise_lock_fails_the_lock_file_mise_rewrote_is_restored_too() {
        let dir = repo("0.1.0");
        let before = snapshot(dir.path());
        let root = dir.path().to_owned();
        let f = Fake {
            exits: HashMap::from([("mise lock".to_owned(), 1)]),
            on_exec: Some(Box::new(move |c| {
                if c == "mise lock" {
                    put(&root, "mise.lock", "# half written\n");
                }
            })),
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert_eq!(
            message,
            "mise lock failed (exit 1), the pins and the lock file were put back"
        );
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn a_lock_file_that_did_not_exist_before_is_removed_again_on_failure() {
        let dir = repo("0.1.0");
        std::fs::remove_file(dir.path().join("mise.lock")).unwrap();
        let root = dir.path().to_owned();
        let f = Fake {
            exits: HashMap::from([("mise lock".to_owned(), 1)]),
            on_exec: Some(Box::new(move |c| {
                if c == "mise lock" {
                    put(&root, "mise.lock", "# new\n");
                }
            })),
            ..fake()
        };
        assert!(run(dir.path(), &f, "0.2.0").is_err());
        assert!(!has(dir.path(), "mise.lock"));
    }

    #[test]
    fn a_file_that_cannot_be_put_back_is_named_in_the_error() {
        let dir = repo("0.1.0");
        let root = dir.path().to_owned();
        let f = Fake {
            exits: HashMap::from([("mise lock".to_owned(), 1)]),
            on_exec: Some(Box::new(move |c| {
                if c == "mise lock" {
                    // mise.lock becomes a folder, so writing the old text back to it fails.
                    std::fs::remove_file(root.join("mise.lock")).unwrap();
                    std::fs::create_dir(root.join("mise.lock")).unwrap();
                }
            })),
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert!(
            message.starts_with(
                "mise lock failed (exit 1), the pins and the lock file were put back; restoring "
            ),
            "{message}"
        );
        assert!(message.contains("mise.lock failed:"), "{message}");
        assert_eq!(
            get(dir.path(), MISE_CONFIG),
            mise("0.1.0"),
            "the other files were still put back"
        );
    }

    #[test]
    fn a_file_that_is_there_but_cannot_be_read_stops_the_upgrade_and_is_not_deleted() {
        let dir = repo("0.1.0");
        let lock = dir.path().join("mise.lock");
        std::fs::remove_file(&lock).unwrap();
        // A link to itself: no user can read it, root included.
        std::os::unix::fs::symlink("mise.lock", &lock).unwrap();
        let f = failing("mise install");
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert!(lock.is_symlink(), "{message}");
        assert!(
            message.contains("mise.lock could not be read, so nothing was changed"),
            "{message}"
        );
        assert_eq!(get(dir.path(), "scaffold.pkl"), amends("0.1.0", &h('a')));
        assert!(!calls(&f).iter().any(|c| c.starts_with("exec")));
    }

    #[test]
    fn a_file_that_did_not_exist_and_still_does_not_is_not_a_failed_restore() {
        let dir = repo("0.1.0");
        std::fs::remove_file(dir.path().join("mise.lock")).unwrap();
        let message = run(dir.path(), &failing("mise install"), "0.2.0")
            .unwrap_err()
            .to_string();
        assert_eq!(
            message,
            "mise install failed (exit 1), the pins and the lock file were put back"
        );
        assert!(!has(dir.path(), "mise.lock"));
    }

    #[test]
    fn a_file_that_did_not_exist_and_cannot_be_removed_is_named_in_the_error() {
        let dir = repo("0.1.0");
        std::fs::remove_file(dir.path().join("mise.lock")).unwrap();
        let root = dir.path().to_owned();
        let f = Fake {
            exits: HashMap::from([("mise lock".to_owned(), 1)]),
            on_exec: Some(Box::new(move |c| {
                if c == "mise lock" {
                    // mise.lock appears as a folder, which removing a file cannot remove.
                    std::fs::create_dir(root.join("mise.lock")).unwrap();
                }
            })),
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert!(
            message.starts_with(
                "mise lock failed (exit 1), the pins and the lock file were put back; restoring "
            ),
            "{message}"
        );
        assert!(message.contains("mise.lock failed:"), "{message}");
    }

    #[test]
    fn mise_that_cannot_be_started_puts_everything_back_too() {
        let dir = repo("0.1.0");
        let before = snapshot(dir.path());
        let f = Fake {
            cannot_start: Some("mise install".to_owned()),
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert_eq!(
            message,
            "mise install could not be started (No such file or directory), the pins and the lock file were put back"
        );
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn a_render_that_fails_afterwards_leaves_the_new_pins_in_place_and_reports_its_exit_code() {
        let dir = repo("0.1.0");
        let f = Fake {
            exits: HashMap::from([(render_line(dir.path(), "scaffold.pkl"), 3)]),
            ..fake()
        };
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(r.render_exit, Some(3));
        assert_eq!(get(dir.path(), MISE_CONFIG), mise("0.2.0"));
        assert_eq!(get(dir.path(), "scaffold.pkl"), amends("0.2.0", &h('c')));
    }

    #[test]
    fn a_render_that_cannot_be_started_is_an_error_that_says_the_pins_are_updated() {
        let dir = repo("0.1.0");
        let f = Fake {
            cannot_start: Some(render_line(dir.path(), "scaffold.pkl")),
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert_eq!(
            message,
            "the pins are updated, but the render could not be started (No such file or directory)"
        );
        assert_eq!(get(dir.path(), MISE_CONFIG), mise("0.2.0"));
    }

    #[test]
    fn no_render_stops_after_mise() {
        let dir = repo("0.1.0");
        let f = fake();
        let r = run_with(
            dir.path(),
            &f,
            "0.2.0",
            UpgradeOptions {
                no_render: true,
                ..opts()
            },
        )
        .unwrap();
        let execs: Vec<_> = calls(&f)
            .into_iter()
            .filter(|c| c.starts_with("exec"))
            .collect();
        assert_eq!(execs, ["exec mise install", "exec mise lock"]);
        assert_eq!(r.render_exit, None);
    }

    #[test]
    fn dry_run_downloads_and_verifies_lists_what_would_change_and_writes_and_runs_nothing() {
        let dir = repo("0.1.0");
        let before = snapshot(dir.path());
        let f = fake();
        let r = run_with(
            dir.path(),
            &f,
            "0.2.0",
            UpgradeOptions {
                dry_run: true,
                ..opts()
            },
        )
        .unwrap();
        assert_eq!(snapshot(dir.path()), before);
        let kinds: Vec<_> = calls(&f)
            .iter()
            .map(|c| c.split(' ').next().unwrap().to_owned())
            .collect();
        assert_eq!(kinds, ["fetch", "verify"]);
        assert!(r.dry_run);
        assert!(r.changes.join("\n").contains("0.1.0 -> 0.2.0"));
        assert_eq!(r.render_exit, None);
        assert!(!has(dir.path(), ".pkl-gen"), "a dry run takes no lock");
    }

    #[test]
    fn the_same_version_is_refused_and_an_older_one_needs_force() {
        let dir = repo("0.2.0");
        assert_eq!(
            run(dir.path(), &fake(), "0.2.0").unwrap_err().to_string(),
            "already at 0.2.0"
        );
        let older = repo("0.3.0");
        assert_eq!(
            run(older.path(), &fake(), "0.2.0").unwrap_err().to_string(),
            "0.2.0 is older than 0.3.0, which is pinned now (use --force to go back)"
        );
        let forced = run_with(
            older.path(),
            &fake(),
            "0.2.0",
            UpgradeOptions {
                force: true,
                ..opts()
            },
        )
        .unwrap();
        assert_eq!(forced.to, "0.2.0");
    }

    /// A committed repository pinned to 0.3.0, which moved `old.toml` to `new.toml`, and a fake that knows the move.
    fn moved_repo() -> (crate::testutil::Repo, Fake) {
        let repo = git_repo(&[("new.toml", "a = 1\n"), ("mise.lock", "# lock\n")]);
        put(&repo.root, "scaffold.pkl", &amends("0.3.0", &h('a')));
        put(&repo.root, MISE_CONFIG, &mise("0.3.0"));
        commit_all(&repo.root, "pinned");
        let fake = Fake {
            moves: vec![FileMove {
                from: "old.toml".into(),
                to: "new.toml".into(),
                since: "0.3.0".into(),
                reason: "r".into(),
                manual: None,
            }],
            ..fake()
        };
        (repo, fake)
    }

    fn go_back(root: &Path, f: &Fake) -> Result<UpgradeReport, UpgradeError> {
        let options = UpgradeOptions {
            force: true,
            no_render: true,
            ..opts()
        };
        run_with(root, f, "0.2.0", options)
    }

    #[test]
    fn a_downgrade_reads_the_moves_once_the_release_is_verified_and_makes_them_before_the_config_is_evaluated()
     {
        let (repo, mut f) = moved_repo();
        let root = repo.root.clone();
        f.look = Some(Box::new(move || git(&root, &["status", "--porcelain"])));
        let report = go_back(&repo.root, &f).unwrap();
        assert_eq!(report.changes[0], "move new.toml -> old.toml");
        assert_eq!(report.warnings, Vec::<String>::new());
        assert_eq!(
            calls(&f)[1..4],
            [
                "verify pantheon-org/pantheon-scaffold v0.2.0",
                "contract",
                "evaluate scaffold.pkl"
            ]
        );
        assert!(f.looked.borrow()[0].contains("R  new.toml -> old.toml\n"));
    }

    #[test]
    fn an_upgrade_does_not_read_the_moves() {
        let dir = repo("0.1.0");
        let f = fake();
        let forced = UpgradeOptions {
            force: true,
            ..opts()
        };
        run_with(dir.path(), &f, "0.2.0", forced).unwrap();
        assert!(!calls(&f).contains(&"contract".to_owned()));
    }

    #[test]
    fn an_edit_made_in_a_moved_file_while_the_downgrade_ran_survives_its_failure() {
        let (repo, mut f) = moved_repo();
        let root = repo.root.clone();
        f.exits = HashMap::from([("mise lock".to_owned(), 1)]);
        f.on_exec = Some(Box::new(move |c| {
            if c == "mise lock" {
                put(&root, "old.toml", "mine = 1\n");
            }
        }));
        let message = go_back(&repo.root, &f).unwrap_err().to_string();
        assert_eq!(
            message,
            "mise lock failed (exit 1), the pins and the lock file were put back"
        );
        assert_eq!(get(&repo.root, "new.toml"), "mine = 1\n");
        assert_eq!(git(&repo.root, &["status", "--porcelain"]), " M new.toml\n");
    }

    #[test]
    fn a_moved_file_that_cannot_be_put_back_is_named_in_the_error() {
        let (repo, mut f) = moved_repo();
        let root = repo.root.clone();
        f.exits = HashMap::from([("mise lock".to_owned(), 1)]);
        f.on_exec = Some(Box::new(move |c| {
            if c == "mise lock" {
                put(&root, "new.toml", "in the way\n");
            }
        }));
        let message = go_back(&repo.root, &f).unwrap_err().to_string();
        assert_eq!(
            message,
            "mise lock failed (exit 1), the pins and the lock file were put back; restoring a moved file failed: git mv old.toml new.toml failed"
        );
        assert_eq!(get(&repo.root, MISE_CONFIG), mise("0.3.0"));
    }

    /// [`moved_repo`] for a pkl module, `m.pkl` to `.github/m.pkl`, with `hooks` as the seeded `hk.pkl`.
    fn moved_module(hooks: &[u8]) -> (crate::testutil::Repo, Fake) {
        let (repo, mut f) = moved_repo();
        put(&repo.root, ".github/m.pkl", "a\n");
        std::fs::write(repo.root.join("hk.pkl"), hooks).unwrap();
        commit_all(&repo.root, "module");
        f.files = vec![seed("hk.pkl", "x\n")];
        f.moves = vec![FileMove {
            from: "m.pkl".into(),
            to: ".github/m.pkl".into(),
            since: "0.3.0".into(),
            reason: "r".into(),
            manual: None,
        }];
        (repo, f)
    }

    #[test]
    fn a_downgrade_points_the_seeded_importer_of_a_moved_module_at_the_old_path() {
        let (repo, f) = moved_module(b"import \".github/m.pkl\" as shared\n");
        go_back(&repo.root, &f).unwrap();
        assert!(has(&repo.root, "m.pkl") && !has(&repo.root, ".github/m.pkl"));
        assert_eq!(get(&repo.root, "hk.pkl"), "import \"m.pkl\" as shared\n");
    }

    #[test]
    fn a_failed_downgrade_leaves_the_seeded_importer_byte_for_byte_as_it_was() {
        // The second file names both paths, so rewriting the imports the other way would not give it back.
        for hooks in [
            "import \".github/m.pkl\" as shared\r\nlocal mine = 1",
            "import \"m.pkl\" as old\nimport \".github/m.pkl\" as shared\n",
        ] {
            let (repo, mut f) = moved_module(hooks.as_bytes());
            let root = repo.root.clone();
            f.exits = HashMap::from([("mise lock".to_owned(), 1)]);
            f.look = Some(Box::new(move || get(&root, "hk.pkl")));
            let message = go_back(&repo.root, &f).unwrap_err().to_string();
            assert_eq!(
                message,
                "mise lock failed (exit 1), the pins and the lock file were put back"
            );
            assert!(!f.looked.borrow()[0].contains(".github/"));
            assert_eq!(get(&repo.root, "hk.pkl"), hooks);
            assert_eq!(git(&repo.root, &["status", "--porcelain"]), "");
        }
    }

    #[test]
    fn a_downgrade_stops_at_an_importer_it_cannot_rewrite_and_puts_the_module_back() {
        // Not UTF-8, so the module has moved when its import cannot be rewritten.
        let hooks = b"import \".github/m.pkl\"\n// \xff\n";
        let (repo, f) = moved_module(hooks);
        let message = go_back(&repo.root, &f).unwrap_err().to_string();
        assert!(message.contains("hk.pkl"), "{message}");
        assert!(!calls(&f).iter().any(|c| c.starts_with("evaluate")));
        assert_eq!(std::fs::read(repo.root.join("hk.pkl")).unwrap(), hooks);
        assert_eq!(git(&repo.root, &["status", "--porcelain"]), "");
    }

    #[test]
    fn an_edit_of_a_seeded_pkl_file_survives_when_no_pkl_module_moved() {
        let (repo, mut f) = moved_repo();
        put(&repo.root, "hk.pkl", "a = 1\n");
        commit_all(&repo.root, "hooks");
        f.files = vec![seed("hk.pkl", "x\n")];
        let root = repo.root.clone();
        f.exits = HashMap::from([("mise lock".to_owned(), 1)]);
        f.on_exec = Some(Box::new(move |c| {
            if c == "mise lock" {
                put(&root, "hk.pkl", "mine = 1\n");
            }
        }));
        go_back(&repo.root, &f).unwrap_err();
        assert_eq!(get(&repo.root, "hk.pkl"), "mine = 1\n");
    }

    #[test]
    fn a_downgrade_whose_config_cannot_be_read_warns_and_moves_only_the_pins() {
        let (repo, mut f) = moved_repo();
        f.unreadable = true;
        let report = go_back(&repo.root, &f).unwrap();
        assert_eq!(
            report.warnings,
            ["the config could not be read, so no moved file was put back: pkl said no"]
        );
        assert!(has(&repo.root, "new.toml") && !has(&repo.root, "old.toml"));
        assert!(get(&repo.root, "scaffold.pkl").contains("@0.2.0"));
    }

    #[test]
    fn a_pre_release_is_an_exact_pin_like_any_version_and_a_leading_v_is_accepted() {
        let dir = repo("0.1.0");
        let f = with_text(&format!("{}  pantheon-scaffold@0.2.0-rc.1\n", h('c')));
        let r = run(dir.path(), &f, "v0.2.0-rc.1").unwrap();
        assert_eq!(r.to, "0.2.0-rc.1");
        assert!(get(dir.path(), "scaffold.pkl").contains("pantheon-scaffold@0.2.0-rc.1::sha256:"));
        assert!(calls(&f)[0].ends_with("/v0.2.0-rc.1/checksums.txt"));
    }

    #[test]
    fn a_version_that_is_not_a_version_is_refused_before_anything_is_fetched() {
        let f = fake();
        let message = run(repo("0.1.0").path(), &f, "latest")
            .unwrap_err()
            .to_string();
        assert_eq!(message, "\"latest\" is not a version");
        assert!(calls(&f).is_empty());
    }

    #[test]
    fn a_repository_whose_pins_cannot_be_found_is_an_error_before_anything_is_fetched() {
        let dir = repo("0.1.0");
        put(dir.path(), MISE_CONFIG, "[tools]\nbun = \"1.4.2\"\n");
        let f = fake();
        assert!(
            run(dir.path(), &f, "0.2.0")
                .unwrap_err()
                .to_string()
                .contains(RUNNER_TOOL)
        );
        assert!(calls(&f).is_empty());
    }

    #[test]
    fn a_pinned_version_that_is_not_a_version_is_an_error_not_a_crash() {
        let dir = repo("0.1.0");
        put(dir.path(), "scaffold.pkl", &amends("weird", &h('a')));
        let message = run(dir.path(), &fake(), "0.2.0").unwrap_err().to_string();
        assert_eq!(message, "\"weird\" is not a version");
    }

    #[test]
    fn a_custom_config_file_name_is_used_for_the_pins_and_the_render() {
        let dir = repo("0.1.0");
        put(dir.path(), "other.pkl", &get(dir.path(), "scaffold.pkl"));
        let f = fake();
        run_with(
            dir.path(),
            &f,
            "0.2.0",
            UpgradeOptions {
                config: Some("other.pkl".to_owned()),
                ..opts()
            },
        )
        .unwrap();
        assert!(get(dir.path(), "other.pkl").contains("v0.2.0"));
        assert!(calls(&f).last().unwrap().contains("render other.pkl"));
    }

    fn hold_the_lock(root: &Path) {
        let started = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        put(
            root,
            ".pkl-gen/lock",
            &format!(
                "{{\"pid\":{},\"started\":\"{started}\"}}",
                std::process::id()
            ),
        );
    }

    #[test]
    fn an_upgrade_refuses_while_another_run_holds_the_lock() {
        let dir = repo("0.1.0");
        hold_the_lock(dir.path());
        let f = fake();
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert!(message.contains("is held by process"), "{message}");
        assert!(!calls(&f).iter().any(|c| c.starts_with("exec")));
        assert_eq!(get(dir.path(), MISE_CONFIG), mise("0.1.0"));
    }

    #[test]
    fn the_lock_is_released_before_the_new_runner_renders_so_its_own_render_can_take_it() {
        let dir = repo("0.1.0");
        let locked = std::rc::Rc::new(RefCell::new(None));
        let (seen, root) = (locked.clone(), dir.path().to_owned());
        let f = Fake {
            on_exec: Some(Box::new(move |c| {
                if c.contains("render") {
                    *seen.borrow_mut() = Some(root.join(".pkl-gen/lock").exists());
                }
            })),
            ..fake()
        };
        run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(*locked.borrow(), Some(false));
        assert!(!has(dir.path(), ".pkl-gen/lock"));
    }

    #[test]
    fn the_lock_is_released_after_a_failure_too() {
        let dir = repo("0.1.0");
        assert!(run(dir.path(), &failing("mise install"), "0.2.0").is_err());
        assert!(!has(dir.path(), ".pkl-gen/lock"));
    }

    // What mise lock records for the runner is checked after it runs. Both locks are real output for the published v0.1.1.
    const ALL: &str = include_str!("../tests/data/mise-lock-all-platforms.lock");
    const THREE: &str = include_str!("../tests/data/mise-lock-three-platforms.lock");

    fn lock_writes(root: &Path, text: &'static str) -> Option<OnExec> {
        let root = root.to_owned();
        Some(Box::new(move |c| {
            if c == "mise lock" {
                put(&root, "mise.lock", text);
            }
        }))
    }

    #[test]
    fn a_lock_that_names_platforms_the_runner_is_not_built_for_fails_the_upgrade_and_puts_everything_back()
     {
        let dir = repo("0.1.0");
        let before = snapshot(dir.path());
        let f = Fake {
            on_exec: lock_writes(dir.path(), ALL),
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert!(message.starts_with("mise lock recorded the wrong runner for some platforms, so the pins and the lock file were put back:\n  "), "{message}");
        for needle in ["windows-x64", "macos-x64", "lockfile_platforms"] {
            assert!(message.contains(needle), "{needle}: {message}");
        }
        assert!(
            message.ends_with(
                "lockfile_platforms = [\"linux-x64\", \"linux-arm64\", \"macos-arm64\"] (and \"windows-x64\" with options.windows)"
            ),
            "{message}"
        );
        assert_eq!(snapshot(dir.path()), before);
        assert!(!calls(&f).iter().any(|c| c.contains("render")));
    }

    #[test]
    fn a_lock_limited_to_the_supported_platforms_passes_and_is_kept() {
        let dir = repo("0.1.0");
        let f = Fake {
            on_exec: lock_writes(dir.path(), THREE),
            ..fake()
        };
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(r.render_exit, Some(0));
        assert_eq!(get(dir.path(), "mise.lock"), THREE);
    }

    const WINDOWS_LOCK: &str = "[[tools.\"github:pantheon-org/pantheon-scaffold\"]]\nversion = \"0.2.0\"\n\n[tools.\"github:pantheon-org/pantheon-scaffold\".\"platforms.linux-x64\"]\nurl = \"https://x/pantheon-scaffold-linux-x64\"\n\n[tools.\"github:pantheon-org/pantheon-scaffold\".\"platforms.windows-x64\"]\nurl = \"https://x/pantheon-scaffold-windows-x64.exe\"\n\n[[tools.rumdl]]\nversion = \"0.3.10\"\n\n[tools.rumdl.\"platforms.linux-x64\"]\nurl = \"https://x/rumdl\"\n";

    #[test]
    fn a_lock_that_names_windows_passes_and_warns_for_each_tool_with_no_windows_asset() {
        let dir = repo("0.1.0");
        let f = Fake {
            on_exec: lock_writes(dir.path(), WINDOWS_LOCK),
            ..fake()
        };
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(r.render_exit, Some(0));
        assert_eq!(get(dir.path(), "mise.lock"), WINDOWS_LOCK);
        assert_eq!(
            r.warnings,
            [
                "mise.lock has no windows-x64 asset for rumdl, so a Windows machine cannot install it through this lock: install rumdl there by hand, or remove options.windows to lock the other three platforms only"
            ]
        );
    }

    #[test]
    fn a_lock_for_the_default_platforms_gives_no_windows_warning() {
        let dir = repo("0.1.0");
        let f = Fake {
            on_exec: lock_writes(dir.path(), THREE),
            ..fake()
        };
        assert!(run(dir.path(), &f, "0.2.0").unwrap().warnings.is_empty());
    }

    #[test]
    fn a_lock_with_no_entry_for_the_runner_is_not_an_error() {
        let dir = repo("0.1.0");
        assert_eq!(
            run(dir.path(), &fake(), "0.2.0").unwrap().render_exit,
            Some(0)
        );
    }

    #[test]
    fn a_repository_with_no_lock_file_after_mise_is_not_an_error() {
        let dir = repo("0.1.0");
        std::fs::remove_file(dir.path().join("mise.lock")).unwrap();
        assert_eq!(
            run(dir.path(), &fake(), "0.2.0").unwrap().render_exit,
            Some(0)
        );
    }

    /// A render that adds a tool to `.mise.toml`, and a `mise lock` that records the tools the config names at that moment.
    fn render_adds_a_tool(root: &Path, lock: &'static str) -> Option<OnExec> {
        let root = root.to_owned();
        Some(Box::new(move |c| {
            if c.starts_with("mise x ") {
                let text = get(&root, MISE_CONFIG);
                put(
                    &root,
                    MISE_CONFIG,
                    &format!("{text}betterleaks = \"1.10.1\"\n"),
                );
            }
            if c == "mise lock" && get(&root, MISE_CONFIG).contains("betterleaks") {
                put(&root, "mise.lock", lock);
            }
        }))
    }

    const WITH_BETTERLEAKS: &str = "[[tools.betterleaks]]\nversion = \"1.10.1\"\n";

    fn execs(f: &Fake) -> Vec<String> {
        calls(f)
            .into_iter()
            .filter(|c| c.starts_with("exec"))
            .collect()
    }

    #[test]
    fn a_tool_the_render_adds_is_locked_before_upgrade_ends() {
        let dir = repo("0.1.0");
        let f = Fake {
            on_exec: render_adds_a_tool(dir.path(), WITH_BETTERLEAKS),
            ..fake()
        };
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(get(dir.path(), "mise.lock"), WITH_BETTERLEAKS);
        assert_eq!(
            execs(&f),
            [
                "exec mise install".to_owned(),
                "exec mise lock".to_owned(),
                format!("exec {}", render_line(dir.path(), "scaffold.pkl")),
                "exec mise lock".to_owned(),
            ]
        );
        assert_eq!(r.render_exit, Some(0));
    }

    #[test]
    fn a_tool_a_render_that_then_fails_added_is_locked_too() {
        let dir = repo("0.1.0");
        let f = Fake {
            exits: HashMap::from([(render_line(dir.path(), "scaffold.pkl"), 3)]),
            on_exec: render_adds_a_tool(dir.path(), WITH_BETTERLEAKS),
            ..fake()
        };
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(r.render_exit, Some(3));
        assert_eq!(get(dir.path(), "mise.lock"), WITH_BETTERLEAKS);
    }

    #[test]
    fn the_windows_warnings_come_from_the_lock_made_after_the_render() {
        let dir = repo("0.1.0");
        let f = Fake {
            on_exec: render_adds_a_tool(dir.path(), WINDOWS_LOCK),
            ..fake()
        };
        let r = run(dir.path(), &f, "0.2.0").unwrap();
        assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
        assert!(r.warnings[0].contains("rumdl"), "{:?}", r.warnings);
    }

    /// The second `mise lock` fails: the first one of the run passes.
    struct SecondLockFails {
        fake: Fake,
        locks: std::cell::Cell<u32>,
        cannot_start: bool,
    }

    impl Deps for SecondLockFails {
        fn fetch_text(&self, url: &str) -> Result<String, String> {
            self.fake.fetch_text(url)
        }
        fn verify_attestation(&self, file: &Path, signer: &ReleaseSigner) -> Result<(), String> {
            self.fake.verify_attestation(file, signer)
        }
        fn exec(&self, cmd: &[&str], cwd: &Path) -> Result<i32, String> {
            let code = self.fake.exec(cmd, cwd)?;
            if cmd == ["mise", "lock"] {
                self.locks.set(self.locks.get() + 1);
                if self.locks.get() == 2 {
                    return if self.cannot_start {
                        Err("No such file or directory".to_owned())
                    } else {
                        Ok(1)
                    };
                }
            }
            Ok(code)
        }
        fn evaluate(&self, config: &Path, root: &Path) -> Result<(), String> {
            self.fake.evaluate(config, root)
        }
        fn contract(&self, config: &Path, root: &Path) -> Result<Contract, String> {
            self.fake.contract(config, root)
        }
    }

    #[test]
    fn a_lock_that_fails_after_the_render_is_an_error_that_says_what_to_run() {
        for (cannot_start, cause) in [
            (false, "mise lock failed (exit 1)"),
            (
                true,
                "mise lock could not be started (No such file or directory)",
            ),
        ] {
            let dir = repo("0.1.0");
            let deps = SecondLockFails {
                fake: Fake {
                    on_exec: render_adds_a_tool(dir.path(), WITH_BETTERLEAKS),
                    ..fake()
                },
                locks: std::cell::Cell::new(0),
                cannot_start,
            };
            let message = upgrade(dir.path(), "0.2.0", &opts(), &deps)
                .unwrap_err()
                .to_string();
            assert_eq!(
                message,
                format!(
                    "the upgrade is rendered, but {cause}, so mise.lock may miss a tool: run `mise lock` and commit mise.lock"
                )
            );
            assert_eq!(get(dir.path(), "scaffold.pkl"), amends("0.2.0", &h('c')));
        }
    }

    #[test]
    fn a_wrong_runner_in_the_lock_made_after_the_render_is_an_error() {
        let dir = repo("0.1.0");
        let f = Fake {
            on_exec: render_adds_a_tool(dir.path(), ALL),
            ..fake()
        };
        let message = run(dir.path(), &f, "0.2.0").unwrap_err().to_string();
        assert!(
            message.starts_with(
                "the upgrade is rendered, but mise lock recorded the wrong runner for some platforms:\n  "
            ),
            "{message}"
        );
        assert!(message.contains("lockfile_platforms"), "{message}");
    }

    fn import_line(v: &str, sum: &str) -> String {
        format!(
            "import \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}::sha256:{sum}#/Builtins.pkl\""
        )
    }

    #[test]
    fn upgrade_moves_every_import_of_the_package_with_the_amends_line_and_says_so() {
        let dir = repo("0.1.0");
        let first_line = amends("0.1.0", &h('a')).lines().next().unwrap().to_owned();
        put(
            dir.path(),
            "scaffold.pkl",
            &format!(
                "{first_line}\n{}\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\" }}\n",
                import_line("0.1.0", &h('a'))
            ),
        );
        let r = run(dir.path(), &fake(), "0.2.0").unwrap();
        assert!(get(dir.path(), "scaffold.pkl").contains(&import_line("0.2.0", &h('c'))));
        assert!(!get(dir.path(), "scaffold.pkl").contains("0.1.0"));
        assert!(
            r.changes[0].ends_with(", 1 import of the package"),
            "{}",
            r.changes[0]
        );
    }

    #[test]
    fn two_imports_are_counted_in_the_plural() {
        let dir = repo("0.1.0");
        let first_line = amends("0.1.0", &h('a')).lines().next().unwrap().to_owned();
        let two = format!(
            "{first_line}\n{}\n{}\n",
            import_line("0.1.0", &h('a')),
            import_line("0.1.0", &h('a')).replace("Builtins", "Tools")
        );
        put(dir.path(), "scaffold.pkl", &two);
        let r = run_with(
            dir.path(),
            &fake(),
            "0.2.0",
            UpgradeOptions {
                dry_run: true,
                ..opts()
            },
        )
        .unwrap();
        assert!(
            r.changes[0].ends_with(", 2 imports of the package"),
            "{}",
            r.changes[0]
        );
    }

    #[test]
    fn a_dry_run_lists_the_imports_it_would_move_and_changes_nothing() {
        let dir = repo("0.1.0");
        let first_line = amends("0.1.0", &h('a')).lines().next().unwrap().to_owned();
        let text = format!("{first_line}\n{}\n", import_line("0.1.0", &h('a')));
        put(dir.path(), "scaffold.pkl", &text);
        let r = run_with(
            dir.path(),
            &fake(),
            "0.2.0",
            UpgradeOptions {
                dry_run: true,
                ..opts()
            },
        )
        .unwrap();
        assert!(r.changes[0].contains("1 import"));
        assert_eq!(get(dir.path(), "scaffold.pkl"), text);
    }

    fn manifest_of(root: &Path, files: &[(&str, FileClass, String)]) {
        let mut manifest = Manifest {
            package_version: Some("0.1.0".into()),
            ..Manifest::empty()
        };
        for (path, class, hash) in files {
            manifest.files.insert(
                (*path).to_owned(),
                ManifestEntry {
                    class: *class,
                    hash: Some(hash.clone()),
                    remove_on_detach: false,
                    builtins: Vec::new(),
                },
            );
        }
        put(
            root,
            ".pkl-gen/manifest.json",
            &serialise_manifest(&manifest),
        );
    }

    fn read_hash(root: &Path, path: &str) -> Option<String> {
        crate::manifest::read_manifest(root)
            .unwrap()
            .files
            .get(path)
            .and_then(|e| e.hash.clone())
    }

    #[test]
    fn the_runner_pin_upgrade_writes_into_an_owned_mise_toml_is_recorded_in_the_manifest_so_the_render_that_follows_does_not_read_it_as_a_hand_edit()
     {
        let dir = repo("0.1.0");
        manifest_of(
            dir.path(),
            &[
                (
                    MISE_CONFIG,
                    FileClass::Owned,
                    sha256(&get(dir.path(), MISE_CONFIG)),
                ),
                ("other.txt", FileClass::Owned, h('e')),
            ],
        );
        run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(
            read_hash(dir.path(), MISE_CONFIG),
            Some(sha256(&get(dir.path(), MISE_CONFIG)))
        );
        assert!(get(dir.path(), MISE_CONFIG).contains(&format!("\"{RUNNER_TOOL}\" = \"0.2.0\"")));
        assert_eq!(read_hash(dir.path(), "other.txt"), Some(h('e')));
        assert_eq!(
            crate::manifest::read_manifest(dir.path())
                .unwrap()
                .package_version
                .as_deref(),
            Some("0.1.0")
        );
    }

    #[test]
    fn a_mise_toml_that_was_edited_by_hand_keeps_its_old_hash_so_the_render_still_refuses_it() {
        let dir = repo("0.1.0");
        manifest_of(
            dir.path(),
            &[(
                MISE_CONFIG,
                FileClass::Owned,
                sha256(&get(dir.path(), MISE_CONFIG)),
            )],
        );
        let old = read_hash(dir.path(), MISE_CONFIG);
        put(
            dir.path(),
            MISE_CONFIG,
            &format!("{}# a hand edit\n", get(dir.path(), MISE_CONFIG)),
        );
        run(dir.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(read_hash(dir.path(), MISE_CONFIG), old);
    }

    #[test]
    fn a_repository_with_no_manifest_or_a_mise_toml_the_package_does_not_own_gets_no_manifest_written()
     {
        let none = repo("0.1.0");
        run(none.path(), &fake(), "0.2.0").unwrap();
        assert!(!has(none.path(), ".pkl-gen/manifest.json"));
        let seeded = repo("0.1.0");
        manifest_of(
            seeded.path(),
            &[(
                MISE_CONFIG,
                FileClass::Seed,
                sha256(&get(seeded.path(), MISE_CONFIG)),
            )],
        );
        let before = get(seeded.path(), ".pkl-gen/manifest.json");
        run(seeded.path(), &fake(), "0.2.0").unwrap();
        assert_eq!(get(seeded.path(), ".pkl-gen/manifest.json"), before);
    }

    #[test]
    fn when_mise_lock_fails_the_manifest_is_put_back_with_the_other_files() {
        let dir = repo("0.1.0");
        manifest_of(
            dir.path(),
            &[(
                MISE_CONFIG,
                FileClass::Owned,
                sha256(&get(dir.path(), MISE_CONFIG)),
            )],
        );
        let manifest = get(dir.path(), ".pkl-gen/manifest.json");
        assert!(run(dir.path(), &failing("mise lock"), "0.2.0").is_err());
        assert_eq!(get(dir.path(), ".pkl-gen/manifest.json"), manifest);
    }

    #[test]
    fn a_manifest_that_cannot_be_read_stops_the_upgrade_before_anything_is_written() {
        let dir = repo("0.1.0");
        put(dir.path(), ".pkl-gen/manifest.json", "<<<<<<< x\n");
        let before = snapshot(dir.path());
        let f = fake();
        assert!(
            run(dir.path(), &f, "0.2.0")
                .unwrap_err()
                .to_string()
                .contains("--repair")
        );
        assert_eq!(snapshot(dir.path()), before);
        assert!(!calls(&f).iter().any(|c| c.starts_with("exec")));
    }

    // The real dependencies, with `gh` and `mise` replaced by small scripts that record what they were asked.
    fn script(dir: &Path, name: &str, body: &str) -> OsString {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        settle(&path);
        path.into_os_string()
    }

    #[test]
    fn the_system_attestation_check_runs_gh_with_the_file_and_the_pinned_release_signer() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let deps = SystemDeps {
            gh: script(
                dir.path(),
                "gh",
                &format!("echo \"$@\" > '{}'", log.display()),
            ),
            ..SystemDeps::default()
        };
        assert_eq!(
            deps.verify_attestation(
                Path::new("/x/checksums.txt"),
                &ReleaseSigner::new("o/r", "v1.2.3")
            ),
            Ok(())
        );
        assert_eq!(
            std::fs::read_to_string(log).unwrap().trim(),
            "attestation verify /x/checksums.txt --repo o/r --signer-workflow o/r/.github/workflows/release.yml --source-ref refs/tags/v1.2.3 --deny-self-hosted-runners"
        );
    }

    #[test]
    fn a_failed_attestation_check_gives_what_gh_said() {
        let dir = tempfile::tempdir().unwrap();
        let deps = SystemDeps {
            gh: script(dir.path(), "gh", "echo 'no valid attestation' >&2; exit 1"),
            ..SystemDeps::default()
        };
        assert_eq!(
            deps.verify_attestation(Path::new("f"), &ReleaseSigner::new("o/r", "v1.2.3")),
            Err("no valid attestation".to_owned())
        );
        let silent = SystemDeps {
            gh: script(dir.path(), "gh2", "exit 4"),
            ..SystemDeps::default()
        };
        assert_eq!(
            silent.verify_attestation(Path::new("f"), &ReleaseSigner::new("o/r", "v1.2.3")),
            Err("gh attestation verify exited 4".to_owned())
        );
        let missing = SystemDeps {
            gh: dir.path().join("nope").into_os_string(),
            ..SystemDeps::default()
        };
        assert!(
            missing
                .verify_attestation(Path::new("f"), &ReleaseSigner::new("o/r", "v1.2.3"))
                .unwrap_err()
                .contains("could not run")
        );
    }

    #[test]
    fn the_system_evaluate_runs_pkl_in_the_root_of_the_repository_and_says_what_pkl_said_when_it_fails()
     {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let pkl = script(
            dir.path(),
            "pkl",
            &format!(
                "echo \"$PWD\" >> '{0}'; if [ -n \"$PKL_FAIL\" ]; then echo \"$PKL_FAIL\" >&2; exit 1; fi; echo '{{}}'",
                log.display()
            ),
        );
        put(dir.path(), ".scaffold/config.pkl", "amends \"x\"\n");
        let config = dir.path().join(".scaffold/config.pkl");
        let eval = |fail: Option<&str>| crate::pkl::EvalOptions {
            binary: pkl.clone(),
            attempts: 1,
            env: fail
                .map(|m| vec![("PKL_FAIL".to_owned(), m.to_owned())])
                .unwrap_or_default(),
            ..crate::pkl::EvalOptions::default()
        };
        let ok = SystemDeps {
            eval: eval(None),
            ..SystemDeps::default()
        };
        assert_eq!(ok.evaluate(&config, dir.path()), Ok(()));
        assert_eq!(
            std::fs::read_to_string(&log).unwrap().trim(),
            dir.path().canonicalize().unwrap().display().to_string()
        );
        let broken = SystemDeps {
            eval: eval(Some("preset: step \"x\" does not exist")),
            ..SystemDeps::default()
        };
        let error = broken.evaluate(&config, dir.path()).unwrap_err();
        assert!(error.starts_with("pkl eval failed (exit 1)"), "{error}");
        assert!(
            error.contains("preset: step \"x\" does not exist"),
            "{error}"
        );
    }

    #[test]
    fn the_system_contract_is_read_from_the_root_of_the_repository_and_must_be_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let answer = |body: &str| SystemDeps {
            eval: crate::pkl::EvalOptions {
                binary: script(&root, "pkl", body),
                attempts: 1,
                ..crate::pkl::EvalOptions::default()
            },
            ..SystemDeps::default()
        };
        let config = root.join(".scaffold/config.pkl");
        let good = answer(&format!(
            "test \"$PWD\" = '{}' || exit 1\necho '{{\"schemaVersion\":4,\"files\":[],\"pins\":[],\"escapeHatch\":{{\"uses\":0,\"constructs\":0}}}}'",
            root.display()
        ));
        assert_eq!(good.contract(&config, &root).unwrap().schema_version, 4);
        assert!(answer("echo '{}'").contract(&config, &root).is_err());
    }

    #[test]
    fn the_system_exec_runs_the_program_in_the_folder_and_returns_its_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let mise = script(
            dir.path(),
            "mise",
            &format!(
                "echo \"$PWD|$@\" >> '{0}'; [ \"$1\" = lock ] && exit 7; exit 0",
                log.display()
            ),
        );
        let deps = SystemDeps {
            mise,
            ..SystemDeps::default()
        };
        let work = tempfile::tempdir().unwrap();
        assert_eq!(deps.exec(&["mise", "install"], work.path()), Ok(0));
        assert_eq!(deps.exec(&["mise", "lock"], work.path()), Ok(7));
        let lines: Vec<String> = std::fs::read_to_string(log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        let here = work.path().canonicalize().unwrap().display().to_string();
        assert_eq!(lines, [format!("{here}|install"), format!("{here}|lock")]);
    }

    #[test]
    fn a_program_that_cannot_be_started_is_an_error_and_a_program_killed_by_a_signal_is_minus_one()
    {
        let dir = tempfile::tempdir().unwrap();
        let missing = SystemDeps {
            mise: dir.path().join("nope").into_os_string(),
            ..SystemDeps::default()
        };
        assert!(missing.exec(&["mise", "x"], dir.path()).is_err());
        let killed = SystemDeps {
            mise: script(dir.path(), "mise", "kill -9 $$"),
            ..SystemDeps::default()
        };
        assert_eq!(killed.exec(&["mise", "x"], dir.path()), Ok(-1));
    }

    #[test]
    fn the_system_fetch_reads_a_url_and_reports_a_status() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for (status, body) in [(200, "hello"), (404, "gone")] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 1024];
                let _ = stream.read(&mut buffer);
                let text = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(text.as_bytes());
            }
        });
        let deps = SystemDeps::default();
        assert_eq!(
            deps.fetch_text(&format!("http://{address}/a")),
            Ok("hello".to_owned())
        );
        assert_eq!(
            deps.fetch_text(&format!("http://{address}/b")),
            Err("HTTP 404".to_owned())
        );
    }
}
