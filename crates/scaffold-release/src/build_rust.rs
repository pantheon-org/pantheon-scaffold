//! `scaffold-release build-rust`: builds the runner for one release target, on a machine of that target (the macOS one on a Linux
//! machine too, ADR-0079), and puts it where the release expects it: one file named `pantheon-scaffold-<target>`. Ported from `runner/scripts/build-rust.ts` (Phase 5 of
//! `docs/ts-tooling-rust-port.md`). The release workflow and the pull request checks both run it, so a pull request builds the release
//! binary exactly as a tag will.
//!
//! The Linux builds are static musl binaries, which run on any Linux distribution whatever its glibc; the macOS build is linked by `cargo zigbuild`, and the Windows build is a native MSVC one (`windows-x64`, a `.exe`).
//! `ring`, which rustls uses, has C code. `zig cc` compiles it against musl, so the build needs neither musl-gcc nor the Ubuntu archive.
//! zig and cargo-zigbuild come from mise (`mise.rust-build.toml`, `MISE_ENV=rust-build`), pinned and checksummed in
//! `mise.rust-build.lock`. After the build the tool checks what it made: the binary reports the version it was built for, and a Linux
//! binary is static. A cross-built macOS binary cannot run here, so only its file header is checked; the release workflow runs it on
//! a Mac after publication.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use scaffold_core::semver::parse_semver;
use serde_json::{Map, Value, json};

use crate::json::{quote, stringify_indent_1};
use crate::{TARGETS, binary_name};

/// The Rust target triple of each release target, in the order of `TARGETS`.
pub const TRIPLES: [(&str, &str); 4] = [
    ("linux-x64", "x86_64-unknown-linux-musl"),
    ("linux-arm64", "aarch64-unknown-linux-musl"),
    ("darwin-arm64", "aarch64-apple-darwin"),
    ("windows-x64", "x86_64-pc-windows-msvc"),
];

/// zig's name for a musl triple.
fn zig_target(triple: &str) -> Option<&'static str> {
    match triple {
        "x86_64-unknown-linux-musl" => Some("x86_64-linux-musl"),
        "aarch64-unknown-linux-musl" => Some("aarch64-linux-musl"),
        _ => None,
    }
}

/// A script around `zig cc`, which is the C compiler of a musl build.
#[derive(Debug, PartialEq, Eq)]
pub struct Wrapper {
    pub path: PathBuf,
    pub content: String,
}

/// What to run for a target. Nothing is run to make one, so it can be checked without a toolchain.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub triple: &'static str,
    pub cargo: Vec<String>,
    pub env: Vec<(String, String)>,
    /// Where cargo leaves the binary.
    pub built: PathBuf,
    /// Where the release expects it.
    pub asset: PathBuf,
    pub must_be_static: bool,
    /// The C compiler the build runs; none when the build brings its own (macOS) or needs none (Windows).
    pub wrapper: Option<Wrapper>,
}

/// `zig cc` takes its own `-target`, so the `--target` that the cc crate adds is dropped and every other argument is passed on as it
/// came.
fn wrapper_script(zig_target: &str) -> String {
    format!(
        "#!/bin/sh\nfor a in \"$@\"; do shift; case \"$a\" in --target=*) ;; *) set -- \"$@\" \"$a\" ;; esac; done\nexec zig cc -target {zig_target} \"$@\"\n"
    )
}

/// The build plan for one release target: what to run, where the binary is built and where the release expects it.
///
/// # Errors
///
/// Returns a message when `target` is not one of `TARGETS` or `version` is not a semantic version, with a leading `v`
/// allowed.
pub fn plan(target: &str, version: &str, out: &Path, root: &Path) -> Result<Plan, String> {
    let Some((_, triple)) = TRIPLES.iter().find(|(t, _)| *t == target) else {
        return Err(format!(
            "unknown target {target}, expected one of {}",
            TARGETS.join(", ")
        ));
    };
    let bare = version.strip_prefix('v').unwrap_or(version);
    if parse_semver(bare).is_none() {
        return Err(format!("{} is not a version", quote(version)));
    }
    let wrapper = zig_target(triple).map(|zig| Wrapper {
        path: root
            .join("target")
            .join("zig-cc")
            .join(format!("cc-{triple}")),
        content: wrapper_script(zig),
    });
    let mut env = vec![("SCAFFOLD_VERSION".to_owned(), bare.to_owned())];
    let apple = triple.ends_with("-apple-darwin");
    if apple {
        // zig would otherwise require the newest macOS it knows.
        env.push(("MACOSX_DEPLOYMENT_TARGET".to_owned(), "11.0".to_owned()));
    }
    if let Some(w) = &wrapper {
        env.push((
            format!("CC_{}", triple.replace('-', "_")),
            w.path.to_string_lossy().into_owned(),
        ));
        // aws-lc-sys (the rustls provider ureq uses since 3.6) compiles its jitter-entropy source with UBSan calls, and a static
        // musl link has no UBSan runtime to resolve them (`undefined reference to __ubsan_handle_*`). The OS entropy source stays.
        env.push(("AWS_LC_SYS_NO_JITTER_ENTROPY".to_owned(), "1".to_owned()));
    }
    Ok(Plan {
        triple,
        cargo: [
            if apple { "zigbuild" } else { "build" },
            "--release",
            "--locked",
            "-p",
            "scaffold-cli",
            "--target",
            triple,
        ]
        .map(str::to_owned)
        .to_vec(),
        env,
        built: root.join("target").join(triple).join("release").join(
            if triple.contains("-windows-") {
                "pantheon-scaffold.exe"
            } else {
                "pantheon-scaffold"
            },
        ),
        asset: out.join(binary_name(target)),
        must_be_static: wrapper.is_some(),
        wrapper,
    })
}

impl Plan {
    /// The plan as JSON, in the shape `JSON.stringify` gives the TypeScript one, so the two can be compared byte for byte.
    pub fn to_json(&self) -> Value {
        let env: Map<String, Value> = self
            .env
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        json!({
            "triple": self.triple,
            "cargo": self.cargo,
            "env": env,
            "built": self.built.to_string_lossy(),
            "asset": self.asset.to_string_lossy(),
            "mustBeStatic": self.must_be_static,
            "wrapper": self.wrapper.as_ref().map(|w| json!({
                "path": w.path.to_string_lossy(),
                "content": w.content,
            })),
        })
    }
}

/// `ldd` on a static binary says so, in one of two words depending on how it was linked.
pub fn is_static(ldd: &str) -> bool {
    ldd.contains("not a dynamic executable") || ldd.contains("statically linked")
}

/// The release target of this machine, if any.
pub fn host_target(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("linux", "x86_64") => Some("linux-x64"),
        ("linux", "aarch64") => Some("linux-arm64"),
        ("macos", "aarch64") => Some("darwin-arm64"),
        ("windows", "x86_64") => Some("windows-x64"),
        _ => None,
    }
}

/// Whether a machine of the target `here` can build `target`: its own, and the macOS one from Linux.
pub fn builds_here(here: Option<&str>, target: &str) -> bool {
    here.is_some_and(|h| h == target || (target == "darwin-arm64" && h.starts_with("linux-")))
}

/// Whether the bytes start a 64 bit arm64 Mach-O file: its magic number, then the arm64 CPU type.
pub fn is_arm64_macho(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe, 0x0c, 0, 0, 0x01])
}

#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    pub target: String,
    pub version: String,
    pub out: PathBuf,
    pub print_plan: bool,
}

/// Runs a program with its output going where ours goes, and fails on any exit other than 0.
fn run(program: &str, args: &[String], env: &[(String, String)]) -> Result<(), String> {
    let shown = || format!("{program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .status()
        .map_err(|e| format!("{}: {e}", shown()))?;
    if status.success() {
        return Ok(());
    }
    Err(format!(
        "{} failed (exit {})",
        shown(),
        status.code().unwrap_or(-1)
    ))
}

/// Writes the C compiler wrapper of a musl build, after checking that zig is there to be run by it.
fn make_wrapper(wrapper: &Wrapper) -> Result<(), String> {
    let zig = Command::new("zig").arg("version").output();
    if !zig.is_ok_and(|o| o.status.success()) {
        return Err("zig is not installed: run with MISE_ENV=rust-build so mise installs it (mise.rust-build.toml)".to_owned());
    }
    let io = |e: std::io::Error| format!("{}: {e}", wrapper.path.display());
    if let Some(folder) = wrapper.path.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    std::fs::write(&wrapper.path, &wrapper.content).map_err(io)?;
    scaffold_core::mode::set_executable(&wrapper.path, true).map_err(io)
}

/// Fails unless the binary, run here, reports the version it was built for.
fn check_version(plan: &Plan, version: &str) -> Result<(), String> {
    let expected = version.strip_prefix('v').unwrap_or(version);
    let output = Command::new(&plan.asset)
        .arg("--version")
        .output()
        .map_err(|e| format!("{}: {e}", plan.asset.display()))?;
    let reported = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if reported != expected {
        return Err(format!(
            "the binary reports version {}, expected {expected}",
            quote(&reported)
        ));
    }
    Ok(())
}

/// Builds the binary for the plan, copies it to its asset path and checks it. `runs_here` says whether this machine can run what it
/// built.
fn build(plan: &Plan, version: &str, out: &Path, runs_here: bool) -> Result<(), String> {
    if let Some(wrapper) = &plan.wrapper {
        make_wrapper(wrapper)?;
    }
    run(
        "rustup",
        &["target".into(), "add".into(), plan.triple.into()],
        &[],
    )?;
    run("cargo", &plan.cargo, &plan.env)?;
    let io = |path: &Path| {
        let path = path.to_owned();
        move |e: std::io::Error| format!("{}: {e}", path.display())
    };
    std::fs::create_dir_all(out).map_err(io(out))?;
    std::fs::copy(&plan.built, &plan.asset).map_err(io(&plan.built))?;
    scaffold_core::mode::set_executable(&plan.asset, true).map_err(io(&plan.asset))?;

    if runs_here {
        check_version(plan, version)?;
    } else {
        let bytes = std::fs::read(&plan.asset).map_err(io(&plan.asset))?;
        if !is_arm64_macho(&bytes) {
            return Err(format!(
                "{} is not an arm64 Mach-O file",
                plan.asset.display()
            ));
        }
    }
    // Only a musl build is static, and a musl target is only built on Linux (the host check of `command`), where `ldd` is.
    if plan.must_be_static {
        let ldd = Command::new("ldd").arg(&plan.asset).output();
        let said = ldd.map_or_else(
            |e| e.to_string(),
            |o| {
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                )
            },
        );
        if !is_static(&said) {
            return Err(format!(
                "{} is not a static binary:\n{}",
                plan.asset.display(),
                said.trim()
            ));
        }
    }
    Ok(())
}

/// `build-rust --target <t> [--version <v>] [--out <dir>] [--print-plan]`, run from the root of the checkout. With `--print-plan` it
/// prints what it would run and exits, which is what the differential script compares with the TypeScript plan.
pub(crate) fn command(a: Args, root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let result = (|| -> Result<String, String> {
        let p = plan(&a.target, &a.version, &a.out, root)?;
        if a.print_plan {
            return Ok(stringify_indent_1(&p.to_json()));
        }
        let here = host_target(std::env::consts::OS, std::env::consts::ARCH);
        if !builds_here(here, &a.target) {
            return Err(format!(
                "this machine builds {}, not {}: build each target on a machine of its own",
                here.unwrap_or("no release target"),
                a.target
            ));
        }
        let runs_here = here == Some(a.target.as_str());
        build(&p, &a.version, &a.out, runs_here)?;
        let checked = if runs_here {
            format!(
                "version {}",
                a.version.strip_prefix('v').unwrap_or(&a.version)
            )
        } else {
            "cross-built, not run".to_owned()
        };
        Ok(format!(
            "built {} ({}, {checked})",
            p.asset.display(),
            p.triple
        ))
    })();
    match result {
        Ok(line) => {
            let _ = writeln!(out, "{line}");
            0
        }
        Err(message) => {
            let _ = writeln!(err, "{message}");
            1
        }
    }
}

#[cfg(test)]
mod tests;
