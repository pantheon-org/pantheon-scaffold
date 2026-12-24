//! `doctor` through the real binary, with a fake `pkl` on the PATH that answers the three reads the command makes (the options, the
//! builtins and the contract). These tests are about how the command finds the config, what exit code it gives and what it prints;
//! what the real package says is the scenarios of features/doctor.feature.

use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const FAKE_PKL: &str = r#"#!/bin/sh
case "$*" in
  *doctor.options*)
    if [ -n "$DOCTOR_MISSING" ]; then printf 'pkl eval failed (exit 1):\n-- Pkl Error --\nCannot find property `doctor`.\n' >&2; exit 1; fi
    echo '{"ecosystem":"rust","toolchain":"1.96.1","skills":false,"binary":false,"features":"default","releaseShape":"published","reviewBot":"auto","crateName":null,"skillName":null,"versionFile":null,"without":["plumber"]}' ;;
  *doctor.builtins*)
    if [ -n "$DOCTOR_MISSING" ]; then printf 'pkl eval failed (exit 1):\n-- Pkl Error --\nCannot find property `doctor`.\n' >&2; exit 1; fi
    if [ -n "$DOCTOR_FAIL" ]; then echo "options.plumberMinPoints is 101" >&2; exit 1; fi
    echo '{"cargo-deny":true,"plumber":false}' ;;
  *)
    echo '{"schemaVersion":4,"files":[{"path":"a.yml","class":"owned","mode":"0644","content":""}],"pins":[],"escapeHatch":{"uses":0,"constructs":0}}' ;;
esac
"#;

struct Run {
    code: i32,
    out: String,
    err: String,
}

struct Setup {
    bin: tempfile::TempDir,
    repo: tempfile::TempDir,
}

fn setup() -> Setup {
    let bin = tempfile::tempdir().unwrap();
    let pkl = bin.path().join("pkl");
    std::fs::write(&pkl, FAKE_PKL).unwrap();
    std::fs::set_permissions(&pkl, std::fs::Permissions::from_mode(0o755)).unwrap();
    Setup {
        bin,
        repo: tempfile::tempdir().unwrap(),
    }
}

impl Setup {
    fn config(&self, name: &str) {
        std::fs::write(self.repo.path().join(name), "amends \"x\"\n").unwrap();
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Run {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut command = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"));
        command
            .args(args)
            .current_dir(self.repo.path())
            .env("PATH", path);
        for (name, value) in env {
            command.env(name, value);
        }
        let out = command.output().unwrap();
        Run {
            code: out.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&out.stdout).into_owned(),
            err: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }
}

#[test]
fn a_valid_config_in_the_current_directory_is_reported_with_exit_0() {
    let s = setup();
    s.config("scaffold.pkl");
    let run = s.run(&["doctor"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(
        run.out.starts_with("doctor ok: scaffold.pkl"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("left out: plumber (without)"),
        "{}",
        run.out
    );
    assert!(run.out.contains("would render: 1 files"), "{}", run.out);
}

#[test]
fn a_config_path_is_taken_as_given_whatever_it_is_called() {
    let s = setup();
    s.config("other.pkl");
    let run = s.run(&["doctor", "other.pkl"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(run.out.starts_with("doctor ok: other.pkl"), "{}", run.out);
}

#[test]
fn an_option_goes_with_no_path_and_the_config_is_read_from_the_root() {
    let s = setup();
    s.config("scaffold.pkl");
    let run = s.run(&["doctor", "--json"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(run.out.contains(r#""valid":true"#), "{}", run.out);
}

#[test]
fn a_problem_is_exit_1_with_the_message_in_the_report() {
    let s = setup();
    s.config("scaffold.pkl");
    let run = s.run(&["doctor"], &[("DOCTOR_FAIL", "1")]);
    assert_eq!(run.code, 1, "{}{}", run.out, run.err);
    assert!(run.out.starts_with("doctor found a problem"), "{}", run.out);
    assert!(
        run.out.contains("options.plumberMinPoints is 101"),
        "{}",
        run.out
    );
}

/// A package older than the runner's hidden `doctor` reads renders fine and has no `doctor` member, so both reads fail while the
/// contract parses. The verdict is unknown, and the exit code still fails closed.
#[test]
fn a_package_that_predates_the_doctor_reads_is_unknown_and_exit_1() {
    let s = setup();
    s.config("scaffold.pkl");
    let skew = [("DOCTOR_MISSING", "1")];
    let json = s.run(&["doctor", "--json"], &skew);
    assert_eq!(json.code, 1, "{}{}", json.out, json.err);
    assert!(json.out.contains(r#""valid":null"#), "{}", json.out);
    assert!(
        json.out.contains(r#""path":"a.yml""#),
        "the contract still parsed: {}",
        json.out
    );
    let text = s.run(&["doctor"], &skew);
    assert_eq!(text.code, 1, "{}{}", text.out, text.err);
    assert!(
        text.out.starts_with("doctor could not say: scaffold.pkl"),
        "{}",
        text.out
    );
    assert!(
        text.out.contains("Cannot find property `doctor`"),
        "{}",
        text.out
    );
}

#[test]
fn a_missing_config_is_an_error_that_names_the_file() {
    let s = setup();
    let run = s.run(&["doctor"], &[]);
    assert_eq!(run.code, 1, "{}{}", run.out, run.err);
    assert!(run.err.contains("scaffold.pkl"), "{}", run.err);
    assert!(run.out.is_empty(), "{}", run.out);
}

#[test]
fn a_config_that_is_a_directory_is_not_a_config() {
    let s = setup();
    std::fs::create_dir(s.repo.path().join("scaffold.pkl")).unwrap();
    let run = s.run(&["doctor"], &[]);
    assert_eq!(run.code, 1, "{}{}", run.out, run.err);
}

#[test]
fn doctor_takes_no_other_command_s_options() {
    let s = setup();
    s.config("scaffold.pkl");
    let run = s.run(&["doctor", "--nope"], &[]);
    assert_eq!(run.code, 2, "{}{}", run.out, run.err);
}

#[test]
fn doctor_warns_about_a_skill_the_repository_ships_and_does_not_audit() {
    let s = setup();
    s.config("scaffold.pkl");
    let skill = s.repo.path().join("skills/x");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
    let run = s.run(&["doctor"], &[]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(
        run.out
            .contains("warning: skills/x/SKILL.md is an agent skill this repository ships"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("`skills = true` and `skillName = \"x\"`"),
        "{}",
        run.out
    );
}
