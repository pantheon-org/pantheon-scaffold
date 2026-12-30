//! `builtins` through the real binary, with a fake `pkl` on the PATH that answers the one read the command makes. What the real package
//! lists is covered by `crates/scaffold-package-tests/tests/catalog.rs` and features/builtins.feature.

use std::process::Command;

mod common;
use common::program;

const FAKE_PKL: &str = r#"#!/bin/sh
case "$*" in
  *"renderValue(catalog)"*)
    if [ -n "$CATALOG_MISSING" ]; then printf -- '-- Pkl Error --\nCannot find property `catalog`.\n' >&2; exit 1; fi
    if [ -n "$CATALOG_ODD" ]; then echo '{"builtins":"none"}'; exit 0; fi
    echo '{"builtins":[{"name":"hk","summary":"Renders the hooks","on":true},{"name":"codeql","summary":"Scans the code","on":false,"switchOn":"set `codeql = true` in options"}]}' ;;
  *) echo "unexpected: $*" >&2; exit 1 ;;
esac
"#;

/// The exit code, the output and the error of `builtins` in a repository with a config, or without one.
fn run(args: &[&str], with_config: bool, env: &[(&str, &str)]) -> (i32, String, String) {
    let bin = tempfile::tempdir().unwrap();
    program(&bin.path().join("pkl"), FAKE_PKL);
    let repo = tempfile::tempdir().unwrap();
    if with_config {
        std::fs::write(repo.path().join("scaffold.pkl"), "amends \"x\"\n").unwrap();
    }
    let path = format!(
        "{}:{}",
        bin.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"))
        .arg("builtins")
        .args(args)
        .current_dir(repo.path())
        .env("PATH", path)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn it_prints_the_list_of_the_config_in_the_root() {
    let (code, out, err) = run(&[], true, &[]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with("2 Builtins in a local package: 1 on, 1 off\n"),
        "{out}"
    );
    assert!(out.contains("-> set `codeql = true` in options"), "{out}");
}

#[test]
fn json_prints_one_document() {
    let (code, out, err) = run(&["--json"], true, &[]);
    assert_eq!(code, 0, "{err}");
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["builtins"][0]["name"], "hk");
    assert_eq!(
        value["builtins"][1]["switchOn"],
        "set `codeql = true` in options"
    );
}

#[test]
fn it_fails_without_a_config_an_old_package_or_a_list_it_cannot_read() {
    let (code, _, err) = run(&["none.pkl"], false, &[]);
    assert_eq!(code, 1);
    assert!(err.contains("there is no config here"), "{err}");
    let (code, out, err) = run(&[], true, &[("CATALOG_MISSING", "1")]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("older than the `builtins` command"), "{err}");
    let (code, _, err) = run(&[], true, &[("CATALOG_ODD", "1")]);
    assert_eq!(code, 1);
    assert!(err.contains("invalid type"), "{err}");
}
