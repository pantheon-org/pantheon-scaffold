//! The steps of the release workflow that are code and not shell. Ported from `runner/src/release.ts` and
//! `runner/scripts/release-assets.ts` (Phase 1 of `docs/ts-tooling-rust-port.md`).
//!
//! The command is `scaffold-release release-assets <version | check-tag <tag> | checksums <dir> <version>>`. It reads
//! `pkl/PklProject` under the directory it is run from, so the workflow runs it from the checkout root.

pub mod adoption;
pub mod backlog;
pub mod baseline;
pub mod build_rust;
pub(crate) mod cli;
pub(crate) mod deny;
pub mod json;
pub mod not_doing;
pub mod notify;
pub mod promote;
pub mod smoke;
pub(crate) mod tools;
pub mod update_pins;
pub(crate) mod worktrees;

use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;

use scaffold_core::checksums::{Checksum, format_checksums};
use scaffold_core::semver::parse_semver;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const TARGETS: [&str; 4] = ["linux-x64", "linux-arm64", "darwin-arm64", "windows-x64"];

/// The release asset of a target: `pantheon-scaffold-<target>`, with `.exe` on Windows, where a program must carry it to run.
pub fn binary_name(target: &str) -> String {
    let suffix = if target.starts_with("windows-") {
        ".exe"
    } else {
        ""
    };
    format!("pantheon-scaffold-{target}{suffix}")
}

fn package_file(version: &str) -> String {
    format!("pantheon-scaffold@{version}")
}

/// Every file a release carries. The package files come from `pkl project package`, the binaries from the build.
pub fn asset_names(version: &str) -> Vec<String> {
    let pkg = package_file(version);
    let mut names = vec!["checksums.txt".to_owned()];
    names.extend(TARGETS.iter().map(|t| binary_name(t)));
    names.extend([
        pkg.clone(),
        format!("{pkg}.sha256"),
        format!("{pkg}.zip"),
        format!("{pkg}.zip.sha256"),
    ]);
    names.sort();
    names
}

/// The package version, from the one `version = "..."` line of `pkl/PklProject`.
///
/// # Errors
///
/// Returns a message when `text` has no version line, or more than one.
pub fn pkl_project_version(text: &str) -> Result<String, String> {
    static LINE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"(?m)^[ \t]*version[ \t]*=[ \t]*"([^"]+)""#).expect("valid")
    });
    let mut hits = LINE.captures_iter(text);
    match (hits.next(), hits.next()) {
        (None, _) => Err("PklProject has no version line".to_owned()),
        (Some(_), Some(_)) => Err("PklProject has more than one version line".to_owned()),
        (Some(hit), None) => Ok(hit[1].to_owned()),
    }
}

pub(crate) fn json(text: &str) -> String {
    serde_json::to_string(text).expect("a string serialises")
}

/// The version of a release tag `v<version>`, when what follows the `v` is a version.
pub(crate) fn tag_version(tag: &str) -> Option<String> {
    static TAG: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^v([0-9A-Za-z.-]+)$").expect("valid"));
    TAG.captures(tag)
        .map(|m| m[1].to_owned())
        .filter(|v| parse_semver(v).is_some())
}

/// A release is cut from a tag `v<version>`, and the version must be the one in `pkl/PklProject`, because the package URI is
/// built from it.
///
/// # Errors
///
/// Returns a message when `tag` is not a `v<version>` release tag, when `pkl_project` has no single version line, or when
/// the tag's version differs from the declared one.
pub fn check_tag(tag: &str, pkl_project: &str) -> Result<String, String> {
    let version = tag_version(tag).ok_or_else(|| {
        format!(
            "{} is not a release tag (expected v<major>.<minor>.<patch>[-pre-release])",
            json(tag)
        )
    })?;
    let declared = pkl_project_version(pkl_project)?;
    if declared != version {
        return Err(format!(
            "tag {tag} does not match the PklProject version {declared}"
        ));
    }
    Ok(version)
}

/// The ref a release commit must be reachable from. The release workflow checks out with `fetch-depth: 0`, so it is there.
const MAIN_REF: &str = "origin/main";

/// A release is cut only from a commit on `main`: the tag ruleset blocks moving a tag, not creating one, so a tag pushed on a
/// branch commit would otherwise build, attest and publish code that never reached `main`.
///
/// # Errors
///
/// Returns a message when the commit checked out in `root` is not an ancestor of `origin/main`, or when git cannot tell (no
/// `origin/main` in a shallow checkout, or no repository).
pub fn require_on_main(root: &Path) -> Result<(), String> {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .map_err(|e| format!("could not run git: {e}"))
    };
    let checked = git(&["merge-base", "--is-ancestor", "HEAD", MAIN_REF])?;
    match checked.status.code() {
        Some(0) => Ok(()),
        Some(1) => {
            let head = git(&["rev-parse", "HEAD"])?;
            let sha = String::from_utf8_lossy(&head.stdout).trim().to_owned();
            Err(format!(
                "the tagged commit {sha} is not on {MAIN_REF}: a release is cut only from a commit on main"
            ))
        }
        _ => Err(format!(
            "could not tell whether the tagged commit is on {MAIN_REF} ({}); check out with fetch-depth: 0 so {MAIN_REF} and its history are there",
            String::from_utf8_lossy(&checked.stderr).trim()
        )),
    }
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The text of a one-line file such as `x.sha256`, without its line break.
fn bare(path: &Path) -> Result<String, String> {
    Ok(String::from_utf8_lossy(&read(path)?).trim().to_owned())
}

/// How JavaScript prints the `version` of the package metadata in its message: a missing one is `undefined`.
fn shown(version: Option<&Value>) -> String {
    match version {
        None => "undefined".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

/// The contents of `checksums.txt`: the three binaries, the package metadata file (its checksum is the one pkl checks with
/// `::sha256`) and the zip. Before it is written the package files are checked against each other, so a release that
/// disagrees with itself is never attested.
///
/// # Errors
///
/// Returns a message when a release file is missing or cannot be read, when the package metadata is not valid JSON or
/// names another version, or when the metadata, the zip and the `.sha256` files disagree with one another.
pub fn assemble_checksums(dir: &Path, version: &str) -> Result<String, String> {
    let missing: Vec<String> = asset_names(version)
        .into_iter()
        .filter(|n| n != "checksums.txt" && !dir.join(n).exists())
        .collect();
    if !missing.is_empty() {
        return Err(format!("missing release files: {}", missing.join(", ")));
    }

    let pkg = package_file(version);
    let meta_bytes = read(&dir.join(&pkg))?;
    let zip_bytes = read(&dir.join(format!("{pkg}.zip")))?;
    let meta: Value = serde_json::from_slice(&meta_bytes).map_err(|e| format!("{pkg}: {e}"))?;
    if meta.get("version").and_then(Value::as_str) != Some(version) {
        return Err(format!(
            "the package metadata says version {}, expected {version}",
            shown(meta.get("version"))
        ));
    }
    let zip_sum = sha256(&zip_bytes);
    let meta_sum = sha256(&meta_bytes);
    let declared = meta
        .get("packageZipChecksums")
        .and_then(|c| c.get("sha256"))
        .and_then(Value::as_str);
    if declared != Some(zip_sum.as_str()) {
        return Err(format!(
            "{pkg}.zip does not match the checksum in the package metadata"
        ));
    }
    if bare(&dir.join(format!("{pkg}.sha256")))? != meta_sum {
        return Err(format!("{pkg}.sha256 does not match the metadata file"));
    }
    if bare(&dir.join(format!("{pkg}.zip.sha256")))? != zip_sum {
        return Err(format!("{pkg}.zip.sha256 does not match the zip"));
    }

    let mut entries = Vec::new();
    for target in TARGETS {
        let name = binary_name(target);
        entries.push(Checksum {
            sha256: sha256(&read(&dir.join(&name))?),
            name,
        });
    }
    entries.push(Checksum {
        sha256: meta_sum,
        name: pkg.clone(),
    });
    entries.push(Checksum {
        sha256: zip_sum,
        name: format!("{pkg}.zip"),
    });
    format_checksums(&entries).map_err(|e| e.to_string())
}

fn project_text(root: &Path) -> Result<String, String> {
    let path = root.join("pkl/PklProject");
    std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Runs the command. Exit 0 on success, 1 for a refusal (its message on `err`), 2 for a usage error.
pub fn run<S: AsRef<OsStr>>(
    args: &[S],
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let words: Vec<&OsStr> = args.iter().map(AsRef::as_ref).collect();
    if let Some(spec) = cli::ReleaseCli::spec_request(&words) {
        let _ = write!(out, "{spec}");
        return 0;
    }
    let parsed = match cli::ReleaseCli::parse_from(&words) {
        Ok(parsed) => parsed,
        Err(usage_rs::Error::Help { cmd, long }) => {
            if let Some(page) =
                cli::ReleaseCli::render_help_styled(cmd, long, usage_rs::help::Style::PLAIN)
            {
                let _ = write!(out, "{page}");
            }
            return 0;
        }
        Err(usage_rs::Error::HelpAll { cmd }) => {
            if let Some(page) = usage_rs::help::render_all(cli::ReleaseCli::spec(), cmd) {
                let _ = write!(out, "{page}");
            }
            return 0;
        }
        Err(usage_rs::Error::MissingArgsHelp { cmd }) => {
            if let Some(page) =
                cli::ReleaseCli::render_help_styled(cmd, false, usage_rs::help::Style::PLAIN)
            {
                let _ = write!(err, "{page}");
            }
            return 2;
        }
        Err(error) => {
            let message = usage_rs::render_failure_plain(cli::ReleaseCli::spec(), &words, &error);
            let _ = write!(err, "{message}");
            return 2;
        }
    };
    cli::dispatch(parsed, root, out, err)
}

/// Helpers for the tests that write a script and run it.
#[cfg(test)]
pub(crate) mod testutil {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// The line that makes a script do nothing when it is run as a probe.
    const GUARD: &str = "[ -z \"${SCRIPT_PROBE:-}\" ] || exit 0\n";

    /// Makes a script that was just written ready to run. Running a file fails with ETXTBSY ("text file busy") while any process still
    /// holds it open for writing, and a test thread that forks at the wrong moment holds a copy of the descriptor until its own exec. So
    /// the script gets a guard line that makes a probe run exit at once, and the probe is repeated until it is no longer refused.
    pub(crate) fn settle(path: &Path) {
        let text = std::fs::read_to_string(path).unwrap();
        let (shebang, rest) = text
            .split_once('\n')
            .expect("a script starts with a shebang line");
        std::fs::write(path, format!("{shebang}\n{GUARD}{rest}")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        for _ in 0..500 {
            let probe = Command::new(path)
                .env("SCRIPT_PROBE", "1")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            match probe {
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                other => {
                    other.unwrap();
                    return;
                }
            }
        }
        panic!("{} stayed busy for five seconds", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const VERSION: &str = "0.2.0";

    fn write(dir: &Path, name: &str, bytes: &[u8]) {
        std::fs::write(dir.join(name), bytes).unwrap();
    }

    /// A release folder with a consistent package and fake binaries. Returns the folder.
    fn release_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let pkg = package_file(VERSION);
        let zip = b"zip bytes".to_vec();
        let meta = serde_json::json!({
            "version": VERSION,
            "packageZipChecksums": { "sha256": sha256(&zip) },
        })
        .to_string();
        write(dir.path(), &format!("{pkg}.zip"), &zip);
        write(dir.path(), &pkg, meta.as_bytes());
        write(
            dir.path(),
            &format!("{pkg}.sha256"),
            format!("{}\n", sha256(meta.as_bytes())).as_bytes(),
        );
        write(
            dir.path(),
            &format!("{pkg}.zip.sha256"),
            format!("{}\n", sha256(&zip)).as_bytes(),
        );
        for target in TARGETS {
            write(
                dir.path(),
                &binary_name(target),
                format!("binary for {target}\n").as_bytes(),
            );
        }
        dir
    }

    #[test]
    fn pkl_project_version_reads_the_one_version_line_of_the_package_block() {
        assert_eq!(
            pkl_project_version("package {\n  name = \"x\"\n  version = \"1.2.3\"\n}\n").unwrap(),
            "1.2.3"
        );
        assert!(
            pkl_project_version("package {}\n")
                .unwrap_err()
                .contains("no version")
        );
        assert!(
            pkl_project_version("version = \"1.0.0\"\nversion = \"2.0.0\"\n")
                .unwrap_err()
                .contains("more than one")
        );
    }

    #[test]
    fn a_tag_that_matches_the_pkl_project_version_passes_pre_release_tags_included() {
        assert_eq!(check_tag("v0.2.0", "version = \"0.2.0\"").unwrap(), "0.2.0");
        assert_eq!(
            check_tag("v0.2.0-rc.1", "version = \"0.2.0-rc.1\"").unwrap(),
            "0.2.0-rc.1"
        );
    }

    #[test]
    fn the_real_pkl_project_of_this_repository_agrees_with_its_own_tag() {
        let text = std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pkl/PklProject"),
        )
        .unwrap();
        let version = pkl_project_version(&text).unwrap();
        assert_eq!(check_tag(&format!("v{version}"), &text).unwrap(), version);
    }

    #[test]
    fn a_tag_that_is_not_v_followed_by_a_version_is_refused() {
        for tag in [
            "0.1.0",
            "v0.1",
            "latest",
            "runner-v0.1.0",
            "v0.1.0+build",
            "refs/tags/v0.1.0",
            "v0.1.0\n",
            "",
        ] {
            let error = check_tag(tag, "version = \"0.1.0\"").unwrap_err();
            assert!(error.contains("not a release tag"), "{tag:?}: {error}");
        }
        assert_eq!(
            check_tag("latest", "version = \"0.1.0\"").unwrap_err(),
            "\"latest\" is not a release tag (expected v<major>.<minor>.<patch>[-pre-release])"
        );
    }

    #[test]
    fn a_tag_that_differs_from_the_pkl_project_version_is_refused() {
        assert_eq!(
            check_tag("v0.1.0", "version = \"0.0.0\"").unwrap_err(),
            "tag v0.1.0 does not match the PklProject version 0.0.0"
        );
    }

    #[test]
    fn a_bad_tag_is_refused_before_pkl_project_is_read() {
        // Same order as the TypeScript: the tag is checked first, so a missing version line does not hide it.
        assert!(
            check_tag("latest", "package {}")
                .unwrap_err()
                .contains("not a release tag")
        );
        assert!(
            check_tag("v0.1.0", "package {}")
                .unwrap_err()
                .contains("no version")
        );
    }

    #[test]
    fn the_release_carries_the_package_files_the_three_binaries_and_the_checksums() {
        assert_eq!(
            asset_names("0.1.0"),
            [
                "checksums.txt",
                "pantheon-scaffold-darwin-arm64",
                "pantheon-scaffold-linux-arm64",
                "pantheon-scaffold-linux-x64",
                "pantheon-scaffold-windows-x64.exe",
                "pantheon-scaffold@0.1.0",
                "pantheon-scaffold@0.1.0.sha256",
                "pantheon-scaffold@0.1.0.zip",
                "pantheon-scaffold@0.1.0.zip.sha256",
            ]
        );
    }

    #[test]
    fn checksums_list_the_binaries_the_package_metadata_and_the_zip_and_parse_back() {
        let dir = release_dir();
        let text = assemble_checksums(dir.path(), VERSION).unwrap();
        let parsed = scaffold_core::checksums::parse_checksums(&text).unwrap();
        let names: Vec<&str> = parsed.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "pantheon-scaffold-darwin-arm64",
                "pantheon-scaffold-linux-arm64",
                "pantheon-scaffold-linux-x64",
                "pantheon-scaffold-windows-x64.exe",
                "pantheon-scaffold@0.2.0",
                "pantheon-scaffold@0.2.0.zip",
            ]
        );
        let meta = std::fs::read(dir.path().join("pantheon-scaffold@0.2.0")).unwrap();
        assert_eq!(parsed[4].sha256, sha256(&meta));
        assert_eq!(parsed[2].sha256, sha256(b"binary for linux-x64\n"));
    }

    #[test]
    fn the_metadata_checksum_is_the_one_pkl_checks_with_the_same_as_the_sha256_file() {
        let dir = release_dir();
        let text = assemble_checksums(dir.path(), VERSION).unwrap();
        let on_disk =
            std::fs::read_to_string(dir.path().join("pantheon-scaffold@0.2.0.sha256")).unwrap();
        assert!(text.contains(&format!("{}  pantheon-scaffold@0.2.0\n", on_disk.trim())));
    }

    #[test]
    fn the_checksums_use_two_spaces_and_end_with_one_line_break() {
        let text = assemble_checksums(release_dir().path(), VERSION).unwrap();
        assert!(text.ends_with('\n') && !text.ends_with("\n\n"));
        assert!(text.lines().all(|l| l.as_bytes()[64..66] == *b"  "));
    }

    #[test]
    fn a_missing_binary_or_package_file_is_an_error_that_lists_what_is_missing() {
        let dir = release_dir();
        std::fs::remove_file(dir.path().join("pantheon-scaffold-linux-arm64")).unwrap();
        std::fs::remove_file(dir.path().join("pantheon-scaffold@0.2.0.zip")).unwrap();
        assert_eq!(
            assemble_checksums(dir.path(), VERSION).unwrap_err(),
            "missing release files: pantheon-scaffold-linux-arm64, pantheon-scaffold@0.2.0.zip"
        );
    }

    #[test]
    fn a_zip_that_does_not_match_the_checksum_in_the_metadata_is_refused() {
        let dir = release_dir();
        write(dir.path(), "pantheon-scaffold@0.2.0.zip", b"tampered");
        assert_eq!(
            assemble_checksums(dir.path(), VERSION).unwrap_err(),
            "pantheon-scaffold@0.2.0.zip does not match the checksum in the package metadata"
        );
    }

    #[test]
    fn a_sha256_file_that_does_not_match_its_file_is_refused() {
        let dir = release_dir();
        write(
            dir.path(),
            "pantheon-scaffold@0.2.0.sha256",
            "0".repeat(64).as_bytes(),
        );
        assert_eq!(
            assemble_checksums(dir.path(), VERSION).unwrap_err(),
            "pantheon-scaffold@0.2.0.sha256 does not match the metadata file"
        );
    }

    #[test]
    fn a_zip_sha256_file_that_does_not_match_the_zip_is_refused() {
        let dir = release_dir();
        write(
            dir.path(),
            "pantheon-scaffold@0.2.0.zip.sha256",
            "0".repeat(64).as_bytes(),
        );
        assert_eq!(
            assemble_checksums(dir.path(), VERSION).unwrap_err(),
            "pantheon-scaffold@0.2.0.zip.sha256 does not match the zip"
        );
    }

    #[test]
    fn metadata_for_another_version_is_refused_even_when_its_sha256_file_matches() {
        let dir = release_dir();
        let zip = std::fs::read(dir.path().join("pantheon-scaffold@0.2.0.zip")).unwrap();
        let meta = serde_json::json!({
            "version": "9.9.9",
            "packageZipChecksums": { "sha256": sha256(&zip) },
        })
        .to_string();
        write(dir.path(), "pantheon-scaffold@0.2.0", meta.as_bytes());
        write(
            dir.path(),
            "pantheon-scaffold@0.2.0.sha256",
            sha256(meta.as_bytes()).as_bytes(),
        );
        assert_eq!(
            assemble_checksums(dir.path(), VERSION).unwrap_err(),
            "the package metadata says version 9.9.9, expected 0.2.0"
        );
    }

    #[test]
    fn metadata_with_no_version_says_undefined_like_the_typescript() {
        let dir = release_dir();
        write(dir.path(), "pantheon-scaffold@0.2.0", b"{}");
        assert_eq!(
            assemble_checksums(dir.path(), VERSION).unwrap_err(),
            "the package metadata says version undefined, expected 0.2.0"
        );
    }

    #[test]
    fn metadata_that_is_not_json_is_refused_naming_the_file() {
        let dir = release_dir();
        write(dir.path(), "pantheon-scaffold@0.2.0", b"not json");
        let error = assemble_checksums(dir.path(), VERSION).unwrap_err();
        assert!(error.starts_with("pantheon-scaffold@0.2.0: "), "{error}");
    }

    fn run_in(root: &Path, args: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, root, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn project(version: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("pkl")).unwrap();
        std::fs::write(
            root.path().join("pkl/PklProject"),
            format!("package {{\n  version = \"{version}\"\n}}\n"),
        )
        .unwrap();
        root
    }

    #[test]
    fn the_command_prints_the_version_for_a_matching_tag_and_exits_1_for_another() {
        let root = project("0.2.0");
        assert_eq!(
            run_in(root.path(), &["release-assets", "check-tag", "v0.2.0"]),
            (0, "0.2.0\n".to_owned(), String::new())
        );
        let (code, out, err) = run_in(root.path(), &["release-assets", "check-tag", "v9.9.9"]);
        assert_eq!((code, out.as_str()), (1, ""));
        assert_eq!(
            err,
            "tag v9.9.9 does not match the PklProject version 0.2.0\n"
        );
    }

    /// Runs git in `dir` with no user configuration, hooks or signing, and with the git variables of any hook that runs the
    /// tests cleared, so the commands act on `dir` and nothing else.
    fn git_in(dir: &Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .arg("-C")
            .arg(dir)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    /// A repository for version 0.2.0 whose `origin/main` holds one commit, checked out on a second commit that is only on a
    /// branch.
    fn repo_on_a_branch() -> tempfile::TempDir {
        let root = project("0.2.0");
        git_in(root.path(), &["init", "-q", "-b", "main"]);
        git_in(root.path(), &["add", "."]);
        git_in(root.path(), &["commit", "-q", "-m", "on main"]);
        git_in(
            root.path(),
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        );
        git_in(root.path(), &["switch", "-q", "-c", "side"]);
        git_in(
            root.path(),
            &["commit", "-q", "--allow-empty", "-m", "only on side"],
        );
        root
    }

    #[test]
    fn with_require_main_a_tag_on_a_commit_that_is_not_on_main_is_refused() {
        let root = repo_on_a_branch();
        let side = git_in(root.path(), &["rev-parse", "HEAD"]);
        let (code, out, err) = run_in(
            root.path(),
            &["release-assets", "check-tag", "v0.2.0", "--require-main"],
        );
        assert_eq!((code, out.as_str()), (1, ""));
        assert_eq!(
            err,
            format!(
                "the tagged commit {side} is not on origin/main: a release is cut only from a commit on main\n"
            )
        );
    }

    #[test]
    fn with_require_main_a_tag_on_a_commit_on_main_passes() {
        let root = repo_on_a_branch();
        git_in(root.path(), &["switch", "-q", "main"]);
        assert_eq!(
            run_in(
                root.path(),
                &["release-assets", "check-tag", "v0.2.0", "--require-main"]
            ),
            (0, "0.2.0\n".to_owned(), String::new())
        );
    }

    #[test]
    fn without_require_main_a_dry_run_on_a_branch_is_not_asked_where_the_commit_is() {
        let root = repo_on_a_branch();
        assert_eq!(
            run_in(root.path(), &["release-assets", "check-tag", "v0.2.0"]),
            (0, "0.2.0\n".to_owned(), String::new())
        );
    }

    #[test]
    fn with_require_main_a_checkout_without_origin_main_is_an_error_that_says_how_to_fetch_it() {
        let root = repo_on_a_branch();
        git_in(
            root.path(),
            &["update-ref", "-d", "refs/remotes/origin/main"],
        );
        let (code, _, err) = run_in(
            root.path(),
            &["release-assets", "check-tag", "v0.2.0", "--require-main"],
        );
        assert_eq!(code, 1);
        assert!(
            err.starts_with("could not tell whether the tagged commit is on origin/main"),
            "{err}"
        );
        assert!(err.contains("fetch-depth: 0"), "{err}");
    }

    #[test]
    fn with_require_main_the_version_is_still_checked_first() {
        let root = repo_on_a_branch();
        git_in(root.path(), &["switch", "-q", "main"]);
        let (code, _, err) = run_in(
            root.path(),
            &["release-assets", "check-tag", "v9.9.9", "--require-main"],
        );
        assert_eq!(
            (code, err.as_str()),
            (
                1,
                "tag v9.9.9 does not match the PklProject version 0.2.0\n"
            )
        );
    }

    #[test]
    fn the_command_prints_the_pkl_project_version_for_a_dry_run_that_has_no_tag() {
        let root = project("0.3.0-rc.1");
        assert_eq!(
            run_in(root.path(), &["release-assets", "version"]),
            (0, "0.3.0-rc.1\n".to_owned(), String::new())
        );
    }

    #[test]
    fn the_command_writes_checksums_txt_into_the_release_folder_and_prints_it() {
        let root = project("0.2.0");
        let dir = release_dir();
        let path = dir.path().to_str().unwrap();
        let (code, out, err) = run_in(root.path(), &["release-assets", "checksums", path, "0.2.0"]);
        assert_eq!((code, err.as_str()), (0, ""));
        let written = std::fs::read_to_string(dir.path().join("checksums.txt")).unwrap();
        assert_eq!(out, written.trim_end().to_owned() + "\n");
        assert_eq!(written.lines().count(), 6);
    }

    #[test]
    fn a_refused_release_folder_writes_no_checksums_txt() {
        let root = project("0.2.0");
        let dir = release_dir();
        std::fs::remove_file(dir.path().join("pantheon-scaffold-linux-x64")).unwrap();
        let path = dir.path().to_str().unwrap();
        let (code, _, err) = run_in(root.path(), &["release-assets", "checksums", path, "0.2.0"]);
        assert_eq!(code, 1);
        assert!(err.contains("missing release files"), "{err}");
        assert!(!dir.path().join("checksums.txt").exists());
    }

    #[test]
    fn a_missing_pkl_project_is_a_refusal_naming_the_file() {
        let root = tempfile::tempdir().unwrap();
        let (code, _, err) = run_in(root.path(), &["release-assets", "version"]);
        assert_eq!(code, 1);
        assert!(err.contains("PklProject"), "{err}");
    }

    #[test]
    fn a_usage_error_exits_2_with_the_usage_line() {
        let root = project("0.2.0");
        for args in [
            &["release-assets"][..],
            &["release-assets", "checksums", "only-one-arg"][..],
            &["release-assets", "check-tag"][..],
            &["release-assets", "version", "extra"][..],
            &["release-assets", "nope"][..],
        ] {
            let (code, out, err) = run_in(root.path(), args);
            assert_eq!(code, 2, "{args:?}");
            assert_eq!(out, "", "{args:?}");
            assert!(!err.is_empty(), "{args:?}");
        }
    }

    #[test]
    fn the_build_rust_command_is_reached_through_run_and_is_listed_in_the_usage() {
        let root = project("0.2.0");
        let (code, out, err) = run_in(root.path(), &["build-rust"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("--target"), "{err}");
        let (code, out, _) = run_in(
            root.path(),
            &["build-rust", "--target", "darwin-arm64", "--print-plan"],
        );
        assert_eq!(code, 0);
        assert!(
            out.contains("\"triple\": \"aarch64-apple-darwin\""),
            "{out}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_non_utf8_argument_is_a_usage_error_not_a_panic() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let argv = [
            OsString::from("baseline"),
            OsString::from("snapshot"),
            OsString::from("tree"),
            OsString::from("binary"),
            OsString::from_vec(vec![0xff]),
        ];
        let code = run(&argv, Path::new("/"), &mut out, &mut err);
        assert_eq!(code, 2);
        assert_eq!(String::from_utf8_lossy(&out), "");
        assert!(
            String::from_utf8_lossy(&err).contains("invalid utf-8 sequence"),
            "{}",
            String::from_utf8_lossy(&err)
        );
    }

    #[test]
    fn the_baseline_and_smoke_commands_are_reached_through_run() {
        let root = project("0.2.0");
        let (code, out, err) = run_in(root.path(), &["baseline"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("scaffold-release baseline"), "{err}");
        let (code, out, err) = run_in(root.path(), &["smoke"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("BINARY"), "{err}");
        let (code, _, err) = run_in(root.path(), &["baseline", "compare", "one"]);
        assert_eq!(code, 2);
        assert!(
            err.contains("CANDIDATE") || err.contains("required"),
            "{err}"
        );
    }

    #[test]
    fn the_spec_endpoint_prints_the_usage_spec() {
        let (code, out, err) = run_in(Path::new("/"), &["__usage_spec__"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("name scaffold-release\n"), "{out}");
        assert!(out.contains("cmd backlog"), "{out}");
    }

    #[test]
    fn help_is_generated_per_command() {
        let (code, out, err) = run_in(Path::new("/"), &["--help"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.contains("Usage: scaffold-release"), "{out}");
        assert!(out.contains("release-assets"), "{out}");
    }

    #[test]
    fn a_command_line_that_names_no_command_is_a_usage_error() {
        let root = project("0.2.0");
        for args in [&[][..], &["something-else", "version"][..]] {
            let (code, out, err) = run_in(root.path(), args);
            assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
            assert!(err.contains("scaffold-release"), "{args:?}: {err}");
        }
    }

    #[test]
    fn a_promote_usage_error_exits_2_with_its_own_usage_line() {
        let root = project("0.2.0");
        for args in [
            &["promote"][..],
            &["promote", "check"][..],
            &["promote", "nope", "v0.2.0"][..],
            &["promote", "check", "v0.2.0", "extra"][..],
        ] {
            let (code, out, err) = run_in(root.path(), args);
            assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
            assert!(!err.is_empty(), "{args:?}");
        }
    }
}
