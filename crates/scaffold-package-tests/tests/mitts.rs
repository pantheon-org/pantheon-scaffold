//! `options.mittsHook` (#736, ADR-0061): the `hk` pre-push test step runs through Mitts, with cargo where Mitts is not installed, through
//! the script the `hk` builtin then renders. Off by default, so a consumer that does not opt in renders what it did before. The script's
//! two paths are covered by `pkl/Builtins/hk/tests/mitts-or-cargo.bats`.

use scaffold_package_tests::pkg::{content, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const SCRIPT: &str = ".github/scripts/mitts-or-cargo.sh";
const ASSET: &str = "pkl/Builtins/hk/assets/mitts-or-cargo.sh";
const HK_SHARED: &str = "hk.shared.pkl";
const RUST: &str = "ecosystem = \"rust\"; toolchain = \"1.96.1\"";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; {options} }}\n\
         files {{ ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("mitts.pkl");
    std::fs::write(&config, text).unwrap();
    scaffold_package_tests::pkg::eval(&config)
}

/// Renders a Rust repository with `options`.
fn render(options: &str) -> Value {
    try_render(&format!("{RUST}; {options}")).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

#[test]
fn a_consumer_that_does_not_opt_in_tests_with_cargo_and_gets_no_script() {
    let contract = render("");
    assert!(!has_file(&contract, SCRIPT));
    let shared = content(&contract, HK_SHARED);
    assert!(
        shared.contains(r#"check = "cargo test --workspace --locked""#),
        "{shared}"
    );
    assert!(!shared.contains("mitts"), "{shared}");
}

#[test]
fn opting_in_runs_the_test_step_through_the_script_and_leaves_clippy_on_cargo() {
    let contract = render("mittsHook = true");
    let shared = content(&contract, HK_SHARED);
    assert!(
        shared.contains(
            r#"check = "bash .github/scripts/mitts-or-cargo.sh test --workspace --locked""#
        ),
        "{shared}"
    );
    assert!(
        shared.contains(
            r#"check = "cargo clippy --workspace --all-targets --locked -- -D warnings""#
        ),
        "{shared}"
    );
    assert_eq!(content(&contract, SCRIPT), read(ASSET));
    assert_eq!(mode(&contract, SCRIPT), "0755");
}

#[test]
fn the_test_step_keeps_all_features() {
    let contract = render("mittsHook = true; features = \"all\"");
    let shared = content(&contract, HK_SHARED);
    assert!(
        shared.contains(
            r#"check = "bash .github/scripts/mitts-or-cargo.sh test --workspace --all-features --locked""#
        ),
        "{shared}"
    );
}

#[test]
fn an_option_that_could_change_nothing_is_an_error() {
    for (options, expected) in [
        (
            format!("{RUST}; mittsHook = true; without {{ \"hk\" }}"),
            "options.mittsHook is true but options.without leaves out \"hk\"",
        ),
        (
            format!("{RUST}; mittsHook = true; without {{ \"rust-ci\" }}"),
            "options.mittsHook is true but options.without leaves out \"rust-ci\"",
        ),
        (
            "ecosystem = \"typescript\"; mittsHook = true".to_owned(),
            "options.mittsHook is true but options.ecosystem is \"typescript\"",
        ),
    ] {
        let err = try_render(&options).unwrap_err();
        assert!(err.contains(expected), "{options}: {err}");
    }
}
