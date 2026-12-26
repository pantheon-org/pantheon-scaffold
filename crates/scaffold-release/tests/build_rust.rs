//! `scaffold-release build-rust` run as the workflows run it, against stand-ins for `rustup`, `cargo`, `zig` and `ldd` that record what they
//! were asked and leave a script where cargo would leave the binary. Only the target of this machine can be built, so that is the one
//! tested; the parts that are specific to the other targets are covered by the unit tests of the plan. A machine with no release target
//! (an Intel Mac, Windows) has no build to check, so those tests print that and return.

mod common;

use common::settle;
use scaffold_release::build_rust::{TRIPLES, host_target};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// A file that was written and is then run must not be open in a process forked by another test thread. The tool runs scripts that
/// were written a moment before, so the tests of this file take turns.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Setup {
    root: tempfile::TempDir,
    bin: PathBuf,
    log: PathBuf,
}

/// The release target of this machine as the tool itself decides it, or `None` where the release has none for it. Asking the tool
/// rather than a `cfg!` is what keeps the tests and the refusal in step: a host the tool refuses to build for has nothing to test.
fn host() -> Option<(&'static str, &'static str)> {
    let target = host_target(std::env::consts::OS, std::env::consts::ARCH)?;
    TRIPLES.iter().copied().find(|(name, _)| *name == target)
}

/// Why a test that builds did not run, printed so that a skipped test is not a silent pass.
fn no_release_target() {
    eprintln!(
        "skipped: {}/{} is not a release target of the runner, so there is no build to check (docs/runner-install.md)",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
}

const LINUX: bool = cfg!(target_os = "linux");

/// The cargo command that builds `triple`: the macOS binary is linked by cargo-zigbuild on every machine.
fn cargo_command(triple: &str) -> &'static str {
    if triple.ends_with("-apple-darwin") {
        "zigbuild"
    } else {
        "build"
    }
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    settle(path);
}

fn setup(with_zig: bool) -> Setup {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("fakebin");
    std::fs::create_dir(&bin).unwrap();
    let log = root.path().join("calls.log");
    script(
        &bin.join("rustup"),
        "echo \"rustup $*\" >> \"$LOG\"\n[ -z \"$FAKE_RUSTUP_EXIT\" ] || exit \"$FAKE_RUSTUP_EXIT\"",
    );
    script(
        &bin.join("cargo"),
        "echo \"cargo $*\" >> \"$LOG\"\necho \"SCAFFOLD_VERSION=$SCAFFOLD_VERSION\" >> \"$LOG\"\nenv | grep '^CC_' | sort | sed 's/^/env /' >> \"$LOG\"\n[ -z \"$FAKE_CARGO_EXIT\" ] || exit \"$FAKE_CARGO_EXIT\"\nfor a in \"$@\"; do t=$a; done\nd=target/$t/release\nmkdir -p \"$d\"\nprintf '#!/bin/sh\\necho \"%s\"\\n' \"${FAKE_REPORTS:-$SCAFFOLD_VERSION}\" > \"$d/pantheon-scaffold\"\nchmod 755 \"$d/pantheon-scaffold\"\n[ -z \"$FAKE_MACHO\" ] || printf \"$FAKE_MACHO\" > \"$d/pantheon-scaffold\"",
    );
    script(
        &bin.join("ldd"),
        "printf '%s\\n' \"${FAKE_LDD:-	statically linked}\"",
    );
    if with_zig {
        script(&bin.join("zig"), "echo 0.14.0");
    }
    Setup { root, bin, log }
}

struct Outcome {
    code: i32,
    out: String,
    err: String,
}

fn build(s: &Setup, target: &str, extra: &[&str], env: &[(&str, &str)]) -> Outcome {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The system folders stay on the path for `env`, `grep` and `sh`; the stand-ins come first.
    let path = format!("{}:/usr/bin:/bin", s.bin.display());
    let mut command = Command::new(env!("CARGO_BIN_EXE_scaffold-release"));
    command
        .current_dir(s.root.path())
        .env("PATH", path)
        .env("LOG", &s.log)
        .args(["build-rust", "--target", target, "--version", "1.2.3"])
        .args(extra);
    for (k, v) in env {
        command.env(k, v);
    }
    let output = command.output().unwrap();
    Outcome {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
    }
}

fn calls(s: &Setup) -> String {
    std::fs::read_to_string(&s.log).unwrap_or_default()
}

#[test]
fn a_build_runs_rustup_and_cargo_for_the_target_and_puts_the_binary_where_the_release_expects_it() {
    let Some((target, triple)) = host() else {
        no_release_target();
        return;
    };
    let s = setup(true);
    let result = build(&s, target, &["--out", "dist"], &[]);
    // The tool prints the canonical path, and a temporary directory can sit behind a symlink (`/var` is `/private/var` on macOS).
    let asset = s
        .root
        .path()
        .canonicalize()
        .expect("the temporary directory exists")
        .join("dist")
        .join(format!("pantheon-scaffold-{target}"));
    assert_eq!(result.err, "");
    assert_eq!(result.code, 0);
    assert_eq!(
        result.out,
        format!("built {} ({triple}, version 1.2.3)\n", asset.display())
    );
    let log = calls(&s);
    assert!(
        log.contains(&format!("rustup target add {triple}\n")),
        "{log}"
    );
    let command = cargo_command(triple);
    assert!(
        log.contains(&format!(
            "cargo {command} --release --locked -p scaffold-cli --target {triple}\n"
        )),
        "{log}"
    );
    assert!(log.contains("SCAFFOLD_VERSION=1.2.3\n"), "{log}");
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&asset).unwrap().permissions().mode() & 0o777,
        0o755
    );
    // The wrapper is made, and cargo is told to use it, on the targets that need one.
    let wrapper = s
        .root
        .path()
        .join("target/zig-cc")
        .join(format!("cc-{triple}"));
    assert_eq!(wrapper.is_file(), LINUX);
    let var = format!("env CC_{}={}", triple.replace('-', "_"), wrapper.display());
    assert_eq!(log.contains(&var), LINUX, "{log}");
}

#[test]
fn the_out_folder_is_made_and_dist_is_the_default() {
    let Some((target, _)) = host() else {
        no_release_target();
        return;
    };
    let s = setup(true);
    let result = build(&s, target, &[], &[]);
    assert_eq!(result.code, 0, "{}", result.err);
    let asset = s
        .root
        .path()
        .join("dist")
        .join(format!("pantheon-scaffold-{target}"));
    assert!(asset.is_file());
    let nested = build(&s, target, &["--out", "deep/er/dist"], &[]);
    assert_eq!(nested.code, 0, "{}", nested.err);
    assert!(s.root.path().join("deep/er/dist").is_dir());
}

#[test]
fn a_binary_that_reports_another_version_is_an_error() {
    let Some((target, _)) = host() else {
        no_release_target();
        return;
    };
    let s = setup(true);
    let result = build(&s, target, &[], &[("FAKE_REPORTS", "9.9.9")]);
    assert_eq!(
        (result.code, result.out.as_str(), result.err.as_str()),
        (
            1,
            "",
            "the binary reports version \"9.9.9\", expected 1.2.3\n"
        )
    );
}

#[test]
fn a_failing_cargo_or_rustup_is_an_error_that_names_the_command_and_its_exit_code() {
    let Some((target, triple)) = host() else {
        no_release_target();
        return;
    };
    let s = setup(true);
    let cargo = build(&s, target, &[], &[("FAKE_CARGO_EXIT", "3")]);
    assert_eq!(cargo.code, 1);
    assert_eq!(
        cargo.err,
        format!(
            "cargo {} --release --locked -p scaffold-cli --target {triple} failed (exit 3)\n",
            cargo_command(triple)
        )
    );
    assert!(!s.root.path().join("dist").exists());
    let rustup = build(&s, target, &[], &[("FAKE_RUSTUP_EXIT", "7")]);
    assert_eq!(rustup.code, 1);
    assert_eq!(
        rustup.err,
        format!("rustup target add {triple} failed (exit 7)\n")
    );
}

#[test]
fn a_linux_build_without_zig_says_how_to_get_it() {
    let Some((target, _)) = host() else {
        no_release_target();
        return;
    };
    if !LINUX {
        return;
    }
    let s = setup(false);
    let result = build(&s, target, &[], &[]);
    assert_eq!(result.code, 1);
    assert_eq!(
        result.err,
        "zig is not installed: run with MISE_ENV=rust-build so mise installs it (mise.rust-build.toml)\n"
    );
    assert_eq!(calls(&s), "");
}

#[test]
fn a_linux_binary_that_is_not_static_is_an_error_that_shows_what_ldd_said() {
    let Some((target, _)) = host() else {
        no_release_target();
        return;
    };
    if !LINUX {
        return;
    }
    let s = setup(true);
    let dynamic = "\tlinux-vdso.so.1 (0x00007ffd)\n\tlibc.so.6 => /lib/libc.so.6";
    let result = build(&s, target, &[], &[("FAKE_LDD", dynamic)]);
    let asset = s
        .root
        .path()
        .join("dist")
        .join(format!("pantheon-scaffold-{target}"));
    assert_eq!(result.code, 1);
    assert_eq!(
        result.err,
        format!(
            "{} is not a static binary:\n{}\n",
            asset.display(),
            dynamic.trim()
        )
    );
    let said_static = build(
        &s,
        target,
        &[],
        &[("FAKE_LDD", "\tnot a dynamic executable")],
    );
    assert_eq!(said_static.code, 0, "{}", said_static.err);
}

#[test]
fn the_macos_build_needs_no_zig_and_is_not_checked_for_being_static() {
    let Some((target, _)) = host() else {
        no_release_target();
        return;
    };
    if LINUX {
        return;
    }
    let s = setup(false);
    let result = build(&s, target, &[], &[("FAKE_LDD", "\tlibSystem.B.dylib")]);
    assert_eq!(result.code, 0, "{}", result.err);
    assert!(!s.root.path().join("target/zig-cc").exists());
}

// ADR-0080: a Linux machine cross-builds the macOS binary. It cannot run it, so it checks the file header instead.
#[test]
fn a_linux_machine_cross_builds_the_macos_binary_with_cargo_zigbuild_and_does_not_run_it() {
    if !LINUX || host().is_none() {
        no_release_target();
        return;
    }
    let s = setup(false);
    let header = r"\317\372\355\376\014\000\000\001";
    let result = build(&s, "darwin-arm64", &[], &[("FAKE_MACHO", header)]);
    assert_eq!(result.err, "");
    assert!(
        result
            .out
            .ends_with("(aarch64-apple-darwin, cross-built, not run)\n"),
        "{}",
        result.out
    );
    let log = calls(&s);
    assert!(
        log.contains(
            "cargo zigbuild --release --locked -p scaffold-cli --target aarch64-apple-darwin\n"
        ),
        "{log}"
    );

    let wrong = build(&s, "darwin-arm64", &[], &[("FAKE_MACHO", "not a binary")]);
    assert_eq!(wrong.code, 1);
    assert!(
        wrong
            .err
            .ends_with("pantheon-scaffold-darwin-arm64 is not an arm64 Mach-O file\n"),
        "{}",
        wrong.err
    );
}

#[test]
fn another_target_than_this_machines_is_refused_before_anything_is_run() {
    let s = setup(true);
    let other = match host() {
        Some(("linux-x64", _)) => "linux-arm64",
        _ => "linux-x64",
    };
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let output = Command::new(env!("CARGO_BIN_EXE_scaffold-release"))
        .current_dir(s.root.path())
        .env("PATH", format!("{}:/usr/bin:/bin", s.bin.display()))
        .env("LOG", &s.log)
        .args(["build-rust", "--target", other])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).ends_with(&format!(
        ", not {other}: build each target on a machine of its own\n"
    )));
    assert_eq!(calls(&s), "");
}
