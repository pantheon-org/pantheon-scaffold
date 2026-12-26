//! The retired layout through `run`: `check` fails a consumer that still holds a retired path, `render` warns about each one
//! except the manifest it moves itself, `--strict` refuses, and the package's own repository writes the same manifest path as a consumer
//! (ADR-0062, ADR-0064). The roots are not git repositories, so `render` does not move the retired folders.

use std::path::{Path, PathBuf};

fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn go(items: &[&str]) -> (i32, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = scaffold_cli::run(items, &checkout(), &mut out, &mut err);
    (code, String::from_utf8(err).unwrap())
}

/// Runs a command on the minimal fixture, rendered into `root`: a consumer, because the fixture amends the package from
/// outside that root.
fn consumer(command: &str, root: &Path, extra: &[&str]) -> (i32, String) {
    let checkout = checkout();
    let config = checkout.join("crates/scaffold-package-tests/fixtures/minimal/scaffold.pkl");
    let package = checkout.join("pkl");
    let (config, package, root) = (
        config.display().to_string(),
        package.display().to_string(),
        root.display().to_string(),
    );
    let mut items = vec![
        command,
        config.as_str(),
        "--root",
        root.as_str(),
        "--allow-local-package",
        package.as_str(),
    ];
    items.extend_from_slice(extra);
    go(&items)
}

/// A consumer rendered once on the new layout, then given a retired `presets/` folder and its manifest put back at
/// `.pkl-gen/manifest.json`.
fn retired_consumer() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let (code, err) = consumer("render", root.path(), &[]);
    assert_eq!(code, 0, "{err}");
    std::fs::create_dir_all(root.path().join("presets")).unwrap();
    std::fs::write(root.path().join("presets/old.pkl"), "// a retired Preset\n").unwrap();
    std::fs::create_dir_all(root.path().join(".pkl-gen")).unwrap();
    std::fs::rename(
        root.path().join(".scaffold/manifest.json"),
        root.path().join(".pkl-gen/manifest.json"),
    )
    .unwrap();
    root
}

#[test]
fn check_fails_with_exit_4_naming_every_retired_path_a_consumer_holds() {
    let root = retired_consumer();
    let (code, err) = consumer("check", root.path(), &[]);
    assert_eq!(code, 4, "{err}");
    assert!(err.contains("check: 2 retired path(s)"), "{err}");
    assert!(err.contains("presets/ is retired"), "{err}");
    assert!(err.contains(".pkl-gen/manifest.json is retired"), "{err}");
}

#[test]
fn render_warns_about_a_retired_folder_but_not_the_manifest_it_moves() {
    let root = retired_consumer();
    let (code, err) = consumer("render", root.path(), &[]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("warning: presets/ is retired"), "{err}");
    assert!(!err.contains(".pkl-gen/manifest.json is retired"), "{err}");
    assert!(root.path().join(".scaffold/manifest.json").is_file());
    assert!(!root.path().join(".pkl-gen/manifest.json").exists());
}

#[test]
fn strict_render_refuses_a_retired_path_with_exit_3() {
    let root = retired_consumer();
    let (code, err) = consumer("render", root.path(), &["--strict"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("presets/ is retired"), "{err}");
    assert!(err.contains("(--strict)"), "{err}");
}

fn copy_package(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            if entry.file_name() != "tests" {
                copy_package(&entry.path(), &target);
            }
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn the_packages_own_repository_keeps_its_manifest_under_scaffold_and_moves_nothing_else() {
    let root = tempfile::tempdir().unwrap();
    copy_package(&checkout().join("pkl"), &root.path().join("pkl"));
    std::fs::write(
        root.path().join("scaffold.pkl"),
        "amends \"pkl/Config.pkl\"\n\noptions { ecosystem = \"rust\"; toolchain = \"1.96.1\"; releaseAutomerge = \"always\" }\n",
    )
    .unwrap();
    let (config, package, dir) = (
        root.path().join("scaffold.pkl").display().to_string(),
        root.path().join("pkl").display().to_string(),
        root.path().display().to_string(),
    );
    let (code, err) = go(&[
        "render",
        config.as_str(),
        "--root",
        dir.as_str(),
        "--allow-local-package",
        package.as_str(),
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(root.path().join(".scaffold/manifest.json").is_file());
    assert!(
        !root.path().join(".pkl-gen/manifest.json").exists(),
        "{err}"
    );
    assert!(root.path().join("scaffold.pkl").is_file(), "{err}");
    assert!(!root.path().join(".scaffold/config.pkl").exists(), "{err}");
    assert!(!err.contains("is retired"), "{err}");
}
