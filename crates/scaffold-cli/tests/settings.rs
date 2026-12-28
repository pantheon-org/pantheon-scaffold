//! `settings` through the real binary, with a fake `pkl` that prints the contract and a fake `gh` that keeps one repository's
//! settings in files. No test here reaches GitHub. What each answer of GitHub means is tested in `scaffold_core::settings`; these
//! tests are about which repository is asked, which config is read, and what the command line does with both.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const WANTED: &str = r#","securitySettings":{"privateVulnerabilityReporting":true,"secretScanning":true,"secretScanningPushProtection":true,"dependabotAlerts":true}"#;

struct Run {
    code: i32,
    out: String,
    err: String,
}

struct Setup {
    bin: tempfile::TempDir,
    repo: tempfile::TempDir,
}

/// Writes an executable script. `install` makes the file, so this process never holds it open for writing: a fork from another test
/// thread would keep a copy of that descriptor, and starting the script would fail with ETXTBSY ("text file busy").
fn program(path: &Path, text: &str) {
    let source = path.with_extension("txt");
    fs::write(&source, text).unwrap();
    let status = Command::new("install")
        .args(["-m", "755"])
        .args([&source, path])
        .status()
        .unwrap();
    assert!(status.success(), "install {}", path.display());
}

fn git(root: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    assert!(command.output().unwrap().status.success(), "git {args:?}");
}

/// A checkout of `someone/something` whose config asks for `settings`, on GitHub with only the Dependabot alerts off.
fn setup(settings: &str) -> Setup {
    let bin = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    program(
        &bin.path().join("pkl"),
        &format!(
            "#!/bin/sh\necho '{{\"schemaVersion\":4,\"files\":[],\"pins\":[],\"escapeHatch\":{{\"uses\":0,\"constructs\":0}}{settings}}}'\n"
        ),
    );
    program(
        &bin.path().join("gh"),
        include_str!("../../scaffold-core/tests/data/fake-gh-settings.sh"),
    );
    let state = bin.path().join("state");
    fs::create_dir(&state).unwrap();
    for (name, value) in [
        ("slug", "someone/something"),
        ("private", "false"),
        ("archived", "false"),
        ("scanning", "enabled"),
        ("push", "enabled"),
        ("alerts", "off"),
        ("reporting", "true"),
    ] {
        fs::write(state.join(name), value).unwrap();
    }
    fs::create_dir(repo.path().join(".scaffold")).unwrap();
    fs::write(repo.path().join(".scaffold/config.pkl"), "amends \"x\"\n").unwrap();
    git(repo.path(), &["init", "-q"]);
    git(
        repo.path(),
        &[
            "remote",
            "add",
            "origin",
            "git@github.com:someone/something.git",
        ],
    );
    Setup { bin, repo }
}

impl Setup {
    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Run {
        self.run_in(self.repo.path(), args, env)
    }

    fn run_in(&self, cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> Run {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut command = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"));
        command
            .args(args)
            .current_dir(cwd)
            .env("PATH", path)
            .env_remove("GITHUB_ACTIONS")
            .env_remove("GITHUB_REPOSITORY")
            .env_remove("GH_REPO");
        for (name, value) in env {
            command.env(name, value);
        }
        let output = command.output().unwrap();
        Run {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.bin.path().join("state/log")).unwrap_or_default()
    }

    fn state(&self, name: &str) -> PathBuf {
        self.bin.path().join("state").join(name)
    }
}

#[test]
fn check_reads_the_config_of_the_repository_and_the_settings_of_its_origin() {
    let s = setup(WANTED);
    let run = s.run(&["settings", "check"], &[]);
    assert_eq!(run.code, 4, "{}{}", run.out, run.err);
    assert!(
        run.out
            .starts_with("GitHub security settings of someone/something\n"),
        "{}",
        run.out
    );
    assert!(run.out.contains("off          dependabotAlerts\n"));
    assert!(!s.calls().contains("--method"), "{}", s.calls());

    fs::write(s.state("alerts"), "on").unwrap();
    let run = s.run(&["settings", "check"], &[]);
    assert_eq!((run.code, run.err.as_str()), (0, ""), "{}", run.out);
}

#[test]
fn apply_changes_something_only_with_write() {
    let s = setup(WANTED);
    let run = s.run(&["settings", "apply"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(run.out.contains("would turn on dependabotAlerts"));
    assert!(!s.calls().contains("--method"), "{}", s.calls());

    let run = s.run(&["settings", "apply", "--write"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert_eq!(s.calls().matches("--method").count(), 1);

    let run = s.run(&["settings", "apply", "--write"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert_eq!(s.calls().matches("--method").count(), 1, "a second run");
}

#[test]
fn check_has_no_write_flag() {
    let s = setup(WANTED);
    let run = s.run(&["settings", "check", "--write"], &[]);
    assert_eq!(run.code, 2, "{}{}", run.out, run.err);
    assert_eq!(s.calls(), "");
}

/// In a fork `gh` would choose the upstream repository, and `GH_REPO` names any other one.
#[test]
fn the_origin_remote_decides_the_repository_whatever_gh_would_choose() {
    let s = setup(WANTED);
    git(
        s.repo.path(),
        &[
            "remote",
            "add",
            "upstream",
            "https://github.com/up/stream.git",
        ],
    );
    let run = s.run(
        &["settings", "check"],
        &[
            ("GH_REPO", "other/repository"),
            ("GITHUB_REPOSITORY", "other/repository"),
        ],
    );
    assert_eq!(run.code, 4, "{}{}", run.out, run.err);
    for call in s.calls().lines() {
        assert!(call.contains("repos/someone/something"), "{call}");
    }
}

#[test]
fn a_repository_whose_origin_is_not_on_github_com_is_an_error() {
    let s = setup(WANTED);
    git(
        s.repo.path(),
        &["remote", "set-url", "origin", "https://example.com/a/b.git"],
    );
    let run = s.run(&["settings", "check"], &[]);
    assert_eq!((run.code, run.out.as_str()), (1, ""));
    assert!(
        run.err.contains("`origin` remote") && run.err.contains("github.com"),
        "{}",
        run.err
    );
    assert_eq!(s.calls(), "");
}

#[test]
fn a_config_outside_the_repository_is_refused() {
    let s = setup(WANTED);
    let other = setup(WANTED);
    let config = other.repo.path().join(".scaffold/config.pkl");
    let run = s.run(
        &["settings", "apply", "--write", config.to_str().unwrap()],
        &[],
    );
    assert_eq!((run.code, run.out.as_str()), (3, ""), "{}", run.err);
    assert!(run.err.contains("is not inside"), "{}", run.err);
    assert_eq!(s.calls(), "");
}

/// git walks up to a parent repository, whose settings the config of a folder inside it must not decide.
#[test]
fn a_folder_inside_another_repository_is_refused() {
    let s = setup(WANTED);
    let nested = s.repo.path().join("examples/one");
    fs::create_dir_all(nested.join(".scaffold")).unwrap();
    fs::write(nested.join(".scaffold/config.pkl"), "amends \"x\"\n").unwrap();
    let run = s.run_in(&nested, &["settings", "apply", "--write"], &[]);
    assert_eq!((run.code, run.out.as_str()), (3, ""), "{}", run.err);
    assert!(
        run.err.contains("not the root of a git repository"),
        "{}",
        run.err
    );
    assert_eq!(s.calls(), "");
}

#[test]
fn the_config_and_the_root_can_be_given() {
    let s = setup(WANTED);
    let root = s.repo.path().to_str().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let config = format!("{root}/.scaffold/config.pkl");
    for args in [
        vec!["settings", "check", "--root", root],
        vec!["settings", "check", &config, "--root", root],
    ] {
        let run = s.run_in(elsewhere.path(), &args, &[]);
        assert_eq!(run.code, 4, "{args:?}: {}{}", run.out, run.err);
    }
    let run = s.run(&["settings", "check", "missing.pkl"], &[]);
    assert_eq!(run.code, 1);
    assert!(run.err.contains("there is no config here"), "{}", run.err);
}

#[test]
fn a_package_older_than_the_option_says_to_upgrade() {
    let s = setup("");
    let run = s.run(&["settings", "check"], &[]);
    assert_eq!((run.code, run.out.as_str()), (1, ""));
    assert!(
        run.err.contains("securitySettings") && run.err.contains("pantheon-scaffold upgrade"),
        "{}",
        run.err
    );
    assert_eq!(s.calls(), "");
}

#[test]
fn a_github_actions_job_on_a_public_repository_is_refused() {
    let s = setup(WANTED);
    let run = s.run(&["settings", "check"], &[("GITHUB_ACTIONS", "true")]);
    assert_eq!((run.code, run.out.as_str()), (3, ""), "{}", run.err);
    fs::write(s.state("private"), "true").unwrap();
    let job = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_REPOSITORY", "someone/something"),
    ];
    assert_eq!(
        s.run(&["settings", "check"], &job).code,
        4,
        "its own private repository"
    );
    let job = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_REPOSITORY", "someone/public"),
    ];
    assert_eq!(
        s.run(&["settings", "check"], &job).code,
        3,
        "another repository's log"
    );
    let run = s.run(&["settings", "check"], &[("GITHUB_ACTIONS", "false")]);
    assert_eq!(run.code, 4, "{}{}", run.out, run.err);
}

const HINT: &str = "run `pantheon-scaffold settings check` on your own machine";

/// `upgrade` ends with the new runner's `render`, so this is the line the first upgrade shows.
#[test]
fn a_render_that_brings_a_new_package_version_names_the_check_once_and_calls_no_gh() {
    let uri = r#","packageUri":"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0#/Config.pkl""#;
    let s = setup(&format!("{uri}{WANTED}"));
    let run = s.run(&["render", "--dry-run"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(!run.out.contains(HINT), "a dry run: {}", run.out);

    let run = s.run(&["render"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(
        run.out.lines().last().unwrap().contains(HINT),
        "{}",
        run.out
    );

    let run = s.run(&["render"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(!run.out.contains(HINT), "the same version: {}", run.out);
    assert_eq!(s.calls(), "");

    // A package older than the option has nothing for `settings check` to read.
    let s = setup(uri);
    let run = s.run(&["render"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(!run.out.contains(HINT), "{}", run.out);
}
