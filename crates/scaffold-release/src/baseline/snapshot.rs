//! Renders a pantheon-scaffold tree with one binary and writes what came out, one JSON file per configuration. Ported from
//! `runner/scripts/builtins-baseline/snapshot.ts`: the folder it writes was byte for byte the one the TypeScript wrote, until the pins of the files under `.github/`, of `dist-workspace.toml` and of the manifest were masked in the hashes.
//!
//! Configurations: the tree's own `.scaffold.pkl`, every `crates/scaffold-package-tests/fixtures/*/scaffold.pkl`, and an option matrix written into
//! `<out dir>/_matrix` (skills, binary, compositeAction, features, plus error paths), all built on the tree's `pkl/` folder. Per
//! configuration: the exit code, stdout and stderr of `contract`, `render` and `check`, every file written (path, mode, sha256) and the
//! manifest as text. A render that exits 0 and leaves no manifest is an error, so that a manifest that moves cannot leave the
//! comparison unnoticed. The tree path and the render directory are replaced by placeholders.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use std::sync::LazyLock;

use regex::Regex;
use scaffold_core::manifest::MANIFEST_PATH;
use scaffold_core::pinmask::mask_pinned_uses;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::json::{octal_mode, sort_like_javascript, stringify_indent_1};

/// How the matrix configurations call the aggregators that gained a parameter: `new` is `toolingFiles(options)` and `old` is
/// `toolingFiles()`, for a tree from before the presence work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    Old,
    New,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    pub tree: PathBuf,
    pub binary: PathBuf,
    pub out: PathBuf,
    pub api: Api,
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

impl Run {
    fn to_json(&self) -> Value {
        json!({ "code": self.code, "out": self.out, "err": self.err })
    }
}

/// The paths the output must not name, replaced by placeholders in the order the TypeScript replaces them.
struct Placeholders<'a> {
    dir: PathBuf,
    out: &'a Path,
    tree: &'a Path,
}

impl<'a> Placeholders<'a> {
    /// `dir` is resolved, because it is the directory the runner runs in and a shell reports `$PWD` through its resolved
    /// spelling: a temporary directory under a symlink (macOS `/var` is one) is otherwise replaced in nothing and the
    /// snapshot keeps a host path. `out` and `tree` are passed to the runner as arguments and come back as written, so
    /// they are kept as given.
    fn new(dir: &Path, out: &'a Path, tree: &'a Path) -> Placeholders<'a> {
        Placeholders {
            dir: std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned()),
            out,
            tree,
        }
    }

    fn apply(&self, text: &str) -> String {
        text.replace(&*self.dir.to_string_lossy(), "<dir>")
            .replace(&*self.out.to_string_lossy(), "<out>")
            .replace(&*self.tree.to_string_lossy(), "<tree>")
    }
}

fn run(
    binary: &Path,
    args: &[String],
    dir: &Path,
    placeholders: &Placeholders,
) -> Result<Run, String> {
    let output = Command::new(binary)
        .args(args)
        .current_dir(dir)
        .env("CI", "")
        .output()
        .map_err(|e| format!("{}: {e}", binary.display()))?;
    Ok(Run {
        code: output.status.code().unwrap_or(-1),
        out: placeholders.apply(&String::from_utf8_lossy(&output.stdout)),
        err: placeholders.apply(&String::from_utf8_lossy(&output.stderr)),
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The file cargo-dist reads the commits of its generated release workflow from: the one rendered file outside `.github/` that holds pins.
const DIST_WORKSPACE: &str = "dist-workspace.toml";

/// The text of `dist-workspace.toml` with the commit of every action (`"owner/repo" = "<40 hex>"`) masked.
fn mask_dist_commits(text: &str) -> String {
    static COMMIT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)^(?P<action>"[^"/\s]+/[^"\s]+"[ \t]*=[ \t]*)"[0-9a-f]{40}""#)
            .expect("valid")
    });
    COMMIT.replace_all(text, r#"${action}"<pin>""#).into_owned()
}

/// What a file is hashed as. The pinned `uses:` references of a file under `.github/` and the action commits of
/// `dist-workspace.toml` are masked, and the manifest is hashed with the `hash` of each of those files recomputed from
/// the masked file, so that `update-pins` moving a pin changes neither the file list nor the manifest. Any other file,
/// and a file that is not UTF-8, is hashed as it is.
fn masked_bytes(root: &Path, relative: &str, bytes: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(bytes) {
        Ok(text) if relative.starts_with(".github/") => mask_pinned_uses(text).into_bytes(),
        Ok(text) if relative == DIST_WORKSPACE => mask_dist_commits(text).into_bytes(),
        Ok(text) if relative == MANIFEST_PATH => mask_manifest(root, text).into_bytes(),
        _ => bytes.to_vec(),
    }
}

/// The manifest text with the `hash` of every entry under `.github/`, and of `dist-workspace.toml`, replaced by the hash of that
/// file with its pins masked. An entry whose file is not in the tree keeps its hash. Only the hash is rewritten, so the rest of the text,
/// seeds and presets included, is as it was.
fn mask_manifest(root: &Path, text: &str) -> String {
    static ENTRY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""(?P<path>\.github/[^"]+|dist-workspace\.toml)":\s*\{[^{}]*?"hash":\s*"(?P<hash>[0-9a-f]{64})""#)
            .expect("valid")
    });
    ENTRY
        .replace_all(text, |entry: &regex::Captures| {
            let whole = entry[0].to_owned();
            match std::fs::read(root.join(&entry["path"])) {
                Ok(bytes) => whole.replace(
                    &entry["hash"],
                    &sha256_hex(&masked_bytes(root, &entry["path"], &bytes)),
                ),
                Err(_) => whole,
            }
        })
        .into_owned()
}

/// The permission bits of a file.
#[cfg(unix)]
fn file_mode(path: &Path) -> Result<u32, String> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(meta.permissions().mode())
}

/// A baseline records permission bits, which this platform does not have.
#[cfg(not(unix))]
fn file_mode(path: &Path) -> Result<u32, String> {
    Err(format!(
        "{}: a baseline records permission bits, which Windows does not have; take it on Linux or macOS",
        path.display()
    ))
}

/// Every file under `dir` as `<path> <mode> <sha256>`, sorted, leaving out the scratch folders of the runner.
fn files(dir: &Path) -> Result<Vec<String>, String> {
    fn walk(root: &Path, current: &Path, found: &mut Vec<String>) -> Result<(), String> {
        let read = |e: std::io::Error| format!("{}: {e}", current.display());
        for entry in std::fs::read_dir(current).map_err(read)? {
            let entry = entry.map_err(read)?;
            let full = entry.path();
            let relative = full
                .strip_prefix(root)
                .expect("an entry is under its root")
                .to_string_lossy()
                .into_owned();
            if [".pkl-gen/stage", ".pkl-gen/lock", ".pkl-gen/cache"].contains(&relative.as_str()) {
                continue;
            }
            if entry.file_type().map_err(read)?.is_dir() {
                walk(root, &full, found)?;
            } else {
                let mode = file_mode(&full)?;
                let bytes = std::fs::read(&full).map_err(|e| format!("{}: {e}", full.display()))?;
                let sha = sha256_hex(&masked_bytes(root, &relative, &bytes));
                found.push(format!("{relative} {} {sha}", octal_mode(mode)));
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(dir, dir, &mut found)?;
    sort_like_javascript(&mut found);
    Ok(found)
}

#[derive(Clone)]
struct Opts {
    skills: bool,
    binary: bool,
    composite_action: bool,
    features: &'static str,
    skill_name: Option<&'static str>,
    crate_name: Option<&'static str>,
    runner_version: Option<&'static str>,
    ignore: Option<Vec<&'static str>>,
    without: Option<Vec<&'static str>>,
}

const BASE: Opts = Opts {
    skills: true,
    binary: true,
    composite_action: false,
    features: "default",
    skill_name: Some("demo-skill"),
    crate_name: Some("demo"),
    runner_version: Some("0.1.9"),
    ignore: None,
    without: None,
};

/// The option matrix, in the order the TypeScript builds it.
fn matrix() -> Vec<(String, Opts)> {
    let mut all = Vec::new();
    for skills in [true, false] {
        for binary in [true, false] {
            for composite_action in [false, true] {
                for features in ["default", "all"] {
                    all.push((
                        format!("m-skills-{skills}-binary-{binary}-composite-{composite_action}-features-{features}"),
                        Opts { skills, binary, composite_action, features, ..BASE },
                    ));
                }
            }
        }
    }
    all.push((
        "m-ignore".to_owned(),
        Opts {
            ignore: Some(vec!["serde", "tokio"]),
            ..BASE
        },
    ));
    // Builtins left out (options.without): what mise.toml, hk.shared.pkl, .rumdl.toml and the zizmor header say when something is missing.
    for (name, without) in [
        ("w-hk", vec!["hk"]),
        ("w-rumdl", vec!["rumdl"]),
        ("w-rust-ci", vec!["rust-ci"]),
        ("w-rust-ci-and-toolchain", vec!["rust-ci", "rust-toolchain"]),
        ("w-mise", vec!["mise"]),
        ("w-hk-and-mise", vec!["hk", "mise"]),
    ] {
        all.push((
            name.to_owned(),
            Opts {
                without: Some(without),
                ..BASE
            },
        ));
    }
    all.push((
        "e-no-skill-name".to_owned(),
        Opts {
            skill_name: None,
            ..BASE
        },
    ));
    all.push((
        "e-no-crate-name".to_owned(),
        Opts {
            crate_name: None,
            ..BASE
        },
    ));
    all.push((
        "e-no-runner-version".to_owned(),
        Opts {
            runner_version: None,
            ..BASE
        },
    ));
    all
}

fn quoted_list(items: &[&str]) -> String {
    items
        .iter()
        .map(|x| format!("\"{x}\""))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The text of a matrix configuration.
fn matrix_config(opts: &Opts, tree: &Path, api: Api) -> String {
    let mut lines = vec![
        r#"ecosystem = "rust""#.to_owned(),
        r#"toolchain = "1.96.1""#.to_owned(),
    ];
    if let Some(v) = opts.skill_name {
        lines.push(format!("skillName = \"{v}\""));
    }
    if let Some(v) = opts.crate_name {
        lines.push(format!("crateName = \"{v}\""));
    }
    if let Some(v) = opts.runner_version {
        lines.push(format!("runnerVersion = \"{v}\""));
    }
    lines.push(format!("skills = {}", opts.skills));
    lines.push(format!("binary = {}", opts.binary));
    lines.push(format!("features = \"{}\"", opts.features));
    lines.push(format!("compositeAction = {}", opts.composite_action));
    if let Some(without) = &opts.without {
        lines.push(format!("without {{ {} }}", quoted_list(without)));
    }
    if let Some(ignore) = &opts.ignore {
        lines.push(format!("gitDependencyIgnore {{ {} }}", quoted_list(ignore)));
    }
    let tree = tree.display();
    let tooling = if api == Api::New { "options" } else { "" };
    format!(
        "amends \"file://{tree}/pkl/Config.pkl\"\nimport \"file://{tree}/pkl/Builtins.pkl\"\noptions {{\n  {}\n}}\nworkflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles({tooling})\n  ...Builtins.miseFiles(options)\n  ...Builtins.hkFiles(options)\n}}\n",
        lines.join("\n  ")
    )
}

#[cfg(test)]
pub(super) fn matrix_names() -> Vec<String> {
    matrix().into_iter().map(|(name, _)| name).collect()
}

#[cfg(test)]
pub(super) fn matrix_text(name: &str, tree: &Path, api: Api) -> String {
    let (_, opts) = matrix()
        .into_iter()
        .find(|(n, _)| n == name)
        .expect("a configuration of that name");
    matrix_config(&opts, tree, api)
}

#[cfg(test)]
pub(super) fn files_for_test(dir: &Path) -> Vec<String> {
    files(dir).expect("the files can be listed")
}

#[cfg(test)]
pub(super) fn mask_manifest_for_test(root: &Path, text: &str) -> String {
    mask_manifest(root, text)
}

#[cfg(test)]
pub(super) fn placeholders_for_test(text: &str) -> String {
    Placeholders::new(
        Path::new("/t/out/dir"),
        Path::new("/t/out"),
        Path::new("/t/tree"),
    )
    .apply(text)
}

/// The folder of fixture configurations in a tree: the one the package tests keep them in.
fn fixtures_dir(tree: &Path) -> PathBuf {
    tree.join("crates/scaffold-package-tests/fixtures")
}

/// Renders every configuration and writes the snapshot. Returns the exit code.
pub fn snapshot(args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match snapshot_inner(args, out) {
        Ok(()) => 0,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            1
        }
    }
}

fn collect_configs(
    tree: &Path,
    out_dir: &Path,
    api: Api,
) -> Result<Vec<(String, PathBuf)>, String> {
    let io = |path: &Path| {
        let path = path.to_owned();
        move |e: std::io::Error| format!("{}: {e}", path.display())
    };
    let mut configs: Vec<(String, PathBuf)> = Vec::new();
    if tree.join(".scaffold.pkl").exists() {
        configs.push(("root".to_owned(), tree.join(".scaffold.pkl")));
    }
    let fixtures = fixtures_dir(tree);
    let mut names: Vec<String> = std::fs::read_dir(&fixtures)
        .map_err(io(&fixtures))?
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect();
    sort_like_javascript(&mut names);
    for name in names {
        let config = fixtures.join(&name).join("scaffold.pkl");
        if config.exists() {
            configs.push((format!("fixture-{name}"), config));
        }
    }
    for (name, opts) in matrix() {
        let dir = out_dir.join("_matrix").join(&name);
        std::fs::create_dir_all(&dir).map_err(io(&dir))?;
        let config = dir.join("scaffold.pkl");
        std::fs::write(&config, matrix_config(&opts, tree, api)).map_err(io(&config))?;
        configs.push((name, config));
    }
    Ok(configs)
}

fn snapshot_one(
    name: &str,
    config: &Path,
    binary: &Path,
    out_dir: &Path,
    tree: &Path,
    allow: &[String],
    out: &mut dyn Write,
) -> Result<(), String> {
    let io = |path: &Path| {
        let path = path.to_owned();
        move |e: std::io::Error| format!("{}: {e}", path.display())
    };
    let scratch = tempfile::Builder::new()
        .prefix("builtins-snap-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let placeholders = Placeholders::new(scratch.path(), out_dir, tree);
    // The runner runs here and is given this as `--root`, so it is the resolved path everywhere: the placeholders
    // cannot match the `$PWD` a shell prints otherwise.
    let dir = &placeholders.dir;
    let config_text = config.to_string_lossy().into_owned();
    let dir_text = dir.to_string_lossy().into_owned();
    let contract = run(
        binary,
        &[
            vec!["contract".to_owned(), config_text.clone()],
            allow.to_vec(),
        ]
        .concat(),
        dir,
        &placeholders,
    )?;
    let root_args = |command: &str| {
        [
            vec![
                command.to_owned(),
                config_text.clone(),
                "--root".to_owned(),
                dir_text.clone(),
            ],
            allow.to_vec(),
        ]
        .concat()
    };
    let render = run(binary, &root_args("render"), dir, &placeholders)?;
    let check = run(binary, &root_args("check"), dir, &placeholders)?;
    let manifest_path = dir.join(MANIFEST_PATH);
    let manifest = if manifest_path.exists() {
        placeholders.apply(&mask_manifest(
            dir,
            &std::fs::read_to_string(&manifest_path).map_err(io(&manifest_path))?,
        ))
    } else if render.code == 0 {
        return Err(format!(
            "{name}: render exited 0 and left no manifest at {MANIFEST_PATH}"
        ));
    } else {
        "(none)".to_owned()
    };
    let listed = files(dir)?;
    let mut result = Map::new();
    result.insert("contract".to_owned(), contract.to_json());
    result.insert("render".to_owned(), render.to_json());
    result.insert("check".to_owned(), check.to_json());
    result.insert("files".to_owned(), json!(listed));
    result.insert("manifest".to_owned(), json!(manifest));
    let file = out_dir.join(format!("{name}.json"));
    std::fs::write(&file, stringify_indent_1(&Value::Object(result))).map_err(io(&file))?;
    writeln!(
        out,
        "{name}: contract {}, render {}, check {}, {} files",
        contract.code,
        render.code,
        check.code,
        listed.len()
    )
    .map_err(|e| e.to_string())
}

fn snapshot_inner(args: &Args, out: &mut dyn Write) -> Result<(), String> {
    let Args {
        tree,
        binary,
        out: out_dir,
        api,
    } = args;
    let io = |path: &Path| {
        let path = path.to_owned();
        move |e: std::io::Error| format!("{}: {e}", path.display())
    };
    std::fs::create_dir_all(out_dir).map_err(io(out_dir))?;
    let allow = [
        "--allow-local-package".to_owned(),
        tree.join("pkl").to_string_lossy().into_owned(),
    ];
    let configs = collect_configs(tree, out_dir, *api)?;
    for (name, config) in &configs {
        snapshot_one(name, config, binary, out_dir, tree, &allow, out)?;
    }
    writeln!(
        out,
        "\n{} configurations written to {}",
        configs.len(),
        out_dir.display()
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod run_tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_file_mode_is_the_permission_bits_of_the_file_and_a_missing_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("run.sh");
        std::fs::write(&file, "x").unwrap();
        scaffold_core::mode::set_executable(&file, true).unwrap();
        assert_eq!(file_mode(&file).unwrap() & 0o777, 0o755);
        scaffold_core::mode::set_executable(&file, false).unwrap();
        assert_eq!(file_mode(&file).unwrap() & 0o777, 0o644);
        assert!(
            file_mode(&dir.path().join("missing"))
                .unwrap_err()
                .contains("missing")
        );
    }

    #[test]
    fn the_placeholder_for_the_working_directory_matches_the_resolved_path_a_shell_reports() {
        // A shell prints `$PWD` through the resolved path, so the directory the snapshot runs in must be replaced by its
        // resolved spelling. On macOS `/var` is a symlink and that is what the snapshot test used to miss; the alias
        // here proves it on every host, the Linux runner included.
        let real = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let alias = parent.path().join("alias");
        std::os::unix::fs::symlink(real.path(), &alias).unwrap();
        let reported = std::fs::canonicalize(&alias).unwrap();
        assert_ne!(reported, alias, "the alias is a different spelling");
        let placeholders = Placeholders::new(&alias, Path::new("/t/out"), Path::new("/t/tree"));
        assert_eq!(
            placeholders.apply(&format!("cwd={}", reported.display())),
            "cwd=<dir>"
        );
    }

    #[test]
    fn a_runner_that_is_killed_has_no_exit_code_and_is_recorded_as_exit_minus_1() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("runner");
        std::fs::write(&script, "#!/bin/sh\nkill -9 $$\n").unwrap();
        crate::testutil::settle(&script);
        let placeholders = Placeholders::new(dir.path(), dir.path(), dir.path());
        let result = run(&script, &[], dir.path(), &placeholders).unwrap();
        assert_eq!((result.code, result.out.as_str()), (-1, ""));
    }
}
