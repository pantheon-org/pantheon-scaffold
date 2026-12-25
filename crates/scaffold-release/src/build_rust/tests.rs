use super::*;
use std::path::PathBuf;

fn p(target: &str) -> Plan {
    plan(target, "0.2.0", Path::new("/o"), Path::new("/r")).unwrap()
}

#[test]
fn every_release_target_has_a_rust_target_and_the_linux_ones_are_static_musl_builds() {
    let names: Vec<&str> = TRIPLES.iter().map(|(t, _)| *t).collect();
    assert_eq!(names, TARGETS);
    assert_eq!(
        TRIPLES,
        [
            ("linux-x64", "x86_64-unknown-linux-musl"),
            ("linux-arm64", "aarch64-unknown-linux-musl"),
            ("darwin-arm64", "aarch64-apple-darwin"),
            ("windows-x64", "x86_64-pc-windows-msvc"),
        ]
    );
}

#[test]
fn the_plan_builds_the_command_line_crate_release_locked_for_the_target_with_the_version_set() {
    let plan = p("linux-arm64");
    assert_eq!(plan.triple, "aarch64-unknown-linux-musl");
    assert_eq!(
        plan.cargo,
        [
            "build",
            "--release",
            "--locked",
            "-p",
            "scaffold-cli",
            "--target",
            "aarch64-unknown-linux-musl"
        ]
    );
    assert_eq!(
        plan.env[0],
        ("SCAFFOLD_VERSION".to_owned(), "0.2.0".to_owned())
    );
    assert_eq!(
        plan.built,
        PathBuf::from("/r/target/aarch64-unknown-linux-musl/release/pantheon-scaffold")
    );
    assert_eq!(
        plan.asset,
        PathBuf::from("/o/pantheon-scaffold-linux-arm64")
    );
}

#[test]
fn the_asset_names_are_the_ones_the_release_has_always_used_so_mise_picks_the_same_files() {
    for target in ["linux-x64", "linux-arm64", "darwin-arm64"] {
        assert_eq!(
            p(target).asset,
            PathBuf::from(format!("/o/pantheon-scaffold-{target}"))
        );
    }
}

#[test]
fn the_windows_target_is_a_native_msvc_build_of_an_exe_with_no_c_wrapper_and_no_static_check() {
    let plan = p("windows-x64");
    assert_eq!(plan.triple, "x86_64-pc-windows-msvc");
    assert_eq!(
        plan.built,
        PathBuf::from("/r/target/x86_64-pc-windows-msvc/release/pantheon-scaffold.exe")
    );
    assert_eq!(
        plan.asset,
        PathBuf::from("/o/pantheon-scaffold-windows-x64.exe")
    );
    assert_eq!(plan.wrapper, None);
    assert!(!plan.must_be_static);
    assert_eq!(
        plan.env,
        [("SCAFFOLD_VERSION".to_owned(), "0.2.0".to_owned())]
    );
}

#[test]
fn a_linux_build_compiles_its_c_code_with_a_zig_cc_wrapper_for_its_own_target_and_a_macos_build_has_no_wrapper()
 {
    let x64 = p("linux-x64");
    assert_eq!(
        x64.env[1],
        (
            "CC_x86_64_unknown_linux_musl".to_owned(),
            "/r/target/zig-cc/cc-x86_64-unknown-linux-musl".to_owned()
        )
    );
    let wrapper = x64.wrapper.unwrap();
    assert_eq!(
        wrapper.path,
        PathBuf::from("/r/target/zig-cc/cc-x86_64-unknown-linux-musl")
    );
    assert!(
        wrapper
            .content
            .contains("exec zig cc -target x86_64-linux-musl ")
    );
    let arm = p("linux-arm64");
    assert_eq!(arm.env[1].0, "CC_aarch64_unknown_linux_musl");
    assert!(
        arm.wrapper
            .unwrap()
            .content
            .contains("exec zig cc -target aarch64-linux-musl ")
    );
    assert_eq!(p("darwin-arm64").wrapper, None);
}

// ADR-0079: cargo-zigbuild links the macOS binary on a Linux machine, and the minimum macOS version stays the one rustc gave a native
// build.
#[test]
fn the_macos_build_runs_through_cargo_zigbuild_for_macos_11() {
    let mac = p("darwin-arm64");
    assert_eq!(mac.cargo[0], "zigbuild");
    assert_eq!(
        mac.env[1],
        ("MACOSX_DEPLOYMENT_TARGET".to_owned(), "11.0".to_owned())
    );
    for target in ["linux-x64", "linux-arm64", "windows-x64"] {
        assert_eq!(p(target).cargo[0], "build", "{target}");
    }
}

#[test]
fn a_linux_machine_builds_the_macos_target_too_and_nothing_else_crosses() {
    for here in ["linux-x64", "linux-arm64", "darwin-arm64"] {
        assert!(builds_here(Some(here), "darwin-arm64"), "{here}");
    }
    assert!(builds_here(Some("linux-x64"), "linux-x64"));
    assert!(!builds_here(Some("linux-x64"), "linux-arm64"));
    assert!(!builds_here(Some("linux-x64"), "windows-x64"));
    assert!(!builds_here(Some("windows-x64"), "darwin-arm64"));
    assert!(!builds_here(Some("darwin-arm64"), "linux-x64"));
    assert!(!builds_here(None, "darwin-arm64"));
}

#[test]
fn a_cross_built_binary_must_be_an_arm64_mach_o_file() {
    assert!(is_arm64_macho(&[
        0xcf, 0xfa, 0xed, 0xfe, 0x0c, 0, 0, 0x01, 9
    ]));
    // x86_64 Mach-O, an ELF file and a truncated file.
    assert!(!is_arm64_macho(&[0xcf, 0xfa, 0xed, 0xfe, 0x07, 0, 0, 0x01]));
    assert!(!is_arm64_macho(b"\x7fELF\x02\x01\x01\x00"));
    assert!(!is_arm64_macho(&[0xcf, 0xfa]));
}

#[test]
fn nothing_in_a_plan_needs_musl_gcc_or_the_ubuntu_archive() {
    for target in TARGETS {
        assert!(!format!("{:?}", p(target)).contains("musl-gcc"));
    }
}

#[test]
fn the_wrapper_hands_zig_the_other_arguments_untouched_with_spaces_kept_and_drops_the_target_the_cc_crate_adds()
 {
    let dir = tempfile::tempdir().unwrap();
    let plan = plan("linux-x64", "0.2.0", Path::new("/o"), dir.path()).unwrap();
    let wrapper = plan.wrapper.unwrap();
    std::fs::create_dir_all(wrapper.path.parent().unwrap()).unwrap();
    std::fs::write(&wrapper.path, &wrapper.content).unwrap();
    crate::testutil::settle(&wrapper.path);
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    // A stand-in for zig that prints each argument on its own line.
    let zig = bin.join("zig");
    std::fs::write(
        &zig,
        "#!/bin/sh\nfor a in \"$@\"; do printf \"%s\\n\" \"$a\"; done\n",
    )
    .unwrap();
    crate::testutil::settle(&zig);
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let output = Command::new(&wrapper.path)
        .args([
            "-O3",
            "--target=x86_64-unknown-linux-musl",
            "-I",
            "a dir/with space",
            "-c",
            "x.c",
        ])
        .env("PATH", path)
        .output()
        .unwrap();
    let lines: Vec<String> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        lines,
        [
            "cc",
            "-target",
            "x86_64-linux-musl",
            "-O3",
            "-I",
            "a dir/with space",
            "-c",
            "x.c"
        ]
    );
}

#[test]
fn a_musl_build_leaves_out_the_jitter_entropy_of_aws_lc_and_a_macos_build_keeps_it() {
    // aws-lc-sys builds its jitter-entropy source with UBSan calls that no static musl link can resolve (`__ubsan_handle_*`).
    for target in ["linux-x64", "linux-arm64"] {
        assert!(
            p(target)
                .env
                .contains(&("AWS_LC_SYS_NO_JITTER_ENTROPY".to_owned(), "1".to_owned())),
            "{target}"
        );
    }
    assert!(
        !p("darwin-arm64")
            .env
            .iter()
            .any(|(k, _)| k == "AWS_LC_SYS_NO_JITTER_ENTROPY")
    );
}

#[test]
fn only_the_musl_builds_must_be_static() {
    assert!(p("linux-x64").must_be_static);
    assert!(p("linux-arm64").must_be_static);
    assert!(!p("darwin-arm64").must_be_static);
}

#[test]
fn a_leading_v_is_dropped_from_the_version_and_a_pre_release_is_a_version() {
    let plan = plan("linux-x64", "v0.2.0-rc.1", Path::new("/o"), Path::new("/r")).unwrap();
    assert_eq!(plan.env[0].1, "0.2.0-rc.1");
}

#[test]
fn an_unknown_target_or_a_version_that_is_not_one_is_refused() {
    let o = Path::new("/o");
    let r = Path::new("/r");
    assert_eq!(
        plan("windows-arm64", "0.2.0", o, r).unwrap_err(),
        "unknown target windows-arm64, expected one of linux-x64, linux-arm64, darwin-arm64, windows-x64"
    );
    assert_eq!(
        plan("linux-x64", "latest", o, r).unwrap_err(),
        "\"latest\" is not a version"
    );
}

#[test]
fn ldd_output_says_whether_a_binary_is_static() {
    assert!(is_static("\tnot a dynamic executable\n"));
    assert!(is_static("\tstatically linked\n"));
    assert!(!is_static(
        "\tlinux-vdso.so.1 (0x00007ffd)\n\tlibc.so.6 => /lib/libc.so.6\n"
    ));
    assert!(!is_static(""));
}

#[test]
fn the_host_decides_which_target_can_be_built_here() {
    assert_eq!(host_target("linux", "x86_64"), Some("linux-x64"));
    assert_eq!(host_target("linux", "aarch64"), Some("linux-arm64"));
    assert_eq!(host_target("macos", "aarch64"), Some("darwin-arm64"));
    assert_eq!(host_target("macos", "x86_64"), None);
    assert_eq!(host_target("windows", "x86_64"), Some("windows-x64"));
    assert_eq!(host_target("windows", "aarch64"), None);
    assert_eq!(host_target("linux", "riscv64"), None);
}

fn parse_build(args: &[&str]) -> Result<crate::cli::BuildRustArgs, String> {
    let mut full = vec!["build-rust"];
    full.extend_from_slice(args);
    let parsed = crate::cli::parse_for_test(&full)?;
    let crate::cli::ReleaseCommand::BuildRust(a) = parsed.command else {
        panic!("expected build-rust")
    };
    Ok(a)
}

#[test]
fn the_arguments_are_target_version_and_out_and_the_target_is_required() {
    let a = parse_build(&[
        "--target",
        "linux-x64",
        "--version",
        "1.2.3",
        "--out",
        "out",
    ])
    .unwrap();
    assert_eq!(a.target, "linux-x64");
    assert_eq!(a.version.as_deref(), Some("1.2.3"));
    assert_eq!(a.out, Some(PathBuf::from("out")));
    assert!(!a.print_plan);
    let defaults = parse_build(&["--target", "linux-x64"]).unwrap();
    assert_eq!((defaults.version, defaults.out), (None, None));
    assert!(
        parse_build(&["--target", "x", "--print-plan"])
            .unwrap()
            .print_plan
    );
    assert!(
        parse_build(&["--target"])
            .unwrap_err()
            .contains("a value is required")
    );
    assert!(
        parse_build(&[])
            .unwrap_err()
            .contains("the following required arguments were not provided")
    );
    assert!(
        parse_build(&["--target", "linux-x64", "--version"])
            .unwrap_err()
            .contains("a value is required")
    );
    assert!(
        parse_build(&["--target", "linux-x64", "--out"])
            .unwrap_err()
            .contains("a value is required")
    );
}

#[test]
fn the_plan_is_printed_as_json_in_the_shape_javascript_gives_it() {
    let mac = stringify_indent_1(&p("darwin-arm64").to_json());
    assert_eq!(
        mac,
        "{\n \"triple\": \"aarch64-apple-darwin\",\n \"cargo\": [\n  \"zigbuild\",\n  \"--release\",\n  \"--locked\",\n  \"-p\",\n  \"scaffold-cli\",\n  \"--target\",\n  \"aarch64-apple-darwin\"\n ],\n \"env\": {\n  \"SCAFFOLD_VERSION\": \"0.2.0\",\n  \"MACOSX_DEPLOYMENT_TARGET\": \"11.0\"\n },\n \"built\": \"/r/target/aarch64-apple-darwin/release/pantheon-scaffold\",\n \"asset\": \"/o/pantheon-scaffold-darwin-arm64\",\n \"mustBeStatic\": false,\n \"wrapper\": null\n}"
    );
    let linux: Value =
        serde_json::from_str(&stringify_indent_1(&p("linux-x64").to_json())).unwrap();
    assert_eq!(linux["mustBeStatic"], true);
    assert_eq!(
        linux["env"]["CC_x86_64_unknown_linux_musl"],
        "/r/target/zig-cc/cc-x86_64-unknown-linux-musl"
    );
    assert_eq!(
        linux["wrapper"]["path"],
        "/r/target/zig-cc/cc-x86_64-unknown-linux-musl"
    );
}

fn run_command(args: &[&str]) -> (i32, String, String) {
    let root = tempfile::tempdir().unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let full: Vec<String> = std::iter::once("build-rust".to_owned())
        .chain(args.iter().map(|a| (*a).to_owned()))
        .collect();
    let code = crate::run(&full, root.path(), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn print_plan_prints_the_plan_and_runs_nothing_whatever_the_host() {
    for target in TARGETS {
        let (code, out, err) =
            run_command(&["--target", target, "--version", "1.0.0", "--print-plan"]);
        assert_eq!((code, err.as_str()), (0, ""), "{target}");
        assert!(out.starts_with("{\n \"triple\": "), "{out}");
        assert!(out.ends_with("}\n"), "{out}");
    }
}

#[test]
fn a_target_this_machine_cannot_build_is_refused_and_so_are_bad_arguments() {
    let here = host_target(std::env::consts::OS, std::env::consts::ARCH);
    let other = TARGETS.iter().find(|t| !builds_here(here, t)).unwrap();
    let (code, out, err) = run_command(&["--target", other]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (
            1,
            "",
            format!(
                "this machine builds {}, not {other}: build each target on a machine of its own\n",
                here.unwrap_or("no release target")
            )
            .as_str()
        )
    );
    let (code, out, err) = run_command(&[]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("--target"), "{err}");
    assert_eq!(
        run_command(&["--target", "nope"]).2,
        "unknown target nope, expected one of linux-x64, linux-arm64, darwin-arm64, windows-x64\n"
    );
    assert_eq!(
        run_command(&["--target", "linux-x64", "--version", "x"]).2,
        "\"x\" is not a version\n"
    );
}
