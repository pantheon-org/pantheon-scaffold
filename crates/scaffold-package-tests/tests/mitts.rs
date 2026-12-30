//! `options.mittsHook` (#736) and `options.mittsCi` (#737), ADR-0071: the `hk` pre-push test step, and the `rust-ci` build and test, run through Mitts, with cargo where Mitts is not installed, through
//! the script the `hk` builtin then renders. Off by default, so a consumer that does not opt in renders what it did before. The script's
//! two paths are covered by `pkl/Builtins/hk/tests/mitts-or-cargo.bats`.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const SCRIPT: &str = ".github/scripts/mitts-or-cargo.sh";
const ASSET: &str = "pkl/Builtins/hk/assets/mitts-or-cargo.sh";
const HK_SHARED: &str = ".github/hk.shared.pkl";
const RUST: &str = "ecosystem = \"rust\"; toolchain = \"1.96.1\"; skills = false; binary = false";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; {options} }}\n\
         files {{ ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options); ...Builtins.miseFiles(options) }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n",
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

/// The `build-test` job of the merged testing workflow.
fn build_test(contract: &Value) -> Value {
    parse_yaml(content(contract, workflow_path!("ci-testing.yml"))).expect("the workflow parses")
        ["jobs"]["build-test"]
        .clone()
}

fn runs(job: &Value) -> Vec<&str> {
    job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["run"].as_str())
        .collect()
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
            "ecosystem = \"typescript\"; skills = false; mittsHook = true".to_owned(),
            "options.mittsHook is true but options.ecosystem is \"typescript\"",
        ),
    ] {
        let err = try_render(&options).unwrap_err();
        assert!(err.contains(expected), "{options}: {err}");
    }
}

const PIN: &str =
    r#""github:alex09x/mitts" = { version = "0.6.15", lazy = true, lazy_bins = ["mitts"] }"#;

#[test]
fn a_consumer_that_does_not_opt_in_gets_no_mitts_pin_and_a_cargo_job() {
    let contract = render("");
    let job = build_test(&contract).to_string();
    assert!(
        !job.contains("mitts") && !job.contains("mise-action"),
        "{job}"
    );
    assert!(!content(&contract, ".mise.toml").contains("mitts"));
}

#[test]
fn either_option_pins_mitts_lazily() {
    for options in ["mittsHook = true", "mittsCi = true"] {
        let contract = render(options);
        assert!(content(&contract, ".mise.toml").contains(PIN), "{options}");
    }
}

#[test]
fn mise_toml_of_this_repository_pins_the_same_mitts() {
    assert!(read("mise.toml").contains(PIN));
}

#[test]
fn the_job_installs_mitts_from_the_pin_caches_its_store_and_builds_and_tests_through_it() {
    let contract = render("mittsCi = true");
    let job = build_test(&contract);
    let steps = job["steps"].as_array().unwrap();
    let install = runs(&job)
        .into_iter()
        .find(|r| r.contains("mise install"))
        .expect("an install step");
    assert!(
        install.contains(r#"mise install --locked "github:alex09x/mitts""#),
        "{install}"
    );
    assert!(
        install.contains("mise which mitts"),
        "a job that silently falls back to cargo would look green: {install}"
    );
    assert!(
        steps.iter().any(|s| s["with"]["path"] == "~/.cache/mitts"),
        "the store is not cached"
    );
    assert!(
        steps.iter().any(|s| s["uses"]
            .as_str()
            .is_some_and(|u| u.starts_with("Swatinem/rust-cache@"))),
        "rust-cache is kept"
    );
    let runs = runs(&job);
    assert!(runs.contains(&"bash .github/scripts/mitts-or-cargo.sh build --workspace --locked"));
    assert!(runs.contains(&"bash .github/scripts/mitts-or-cargo.sh test --workspace --locked"));
    assert!(
        runs.iter().any(|r| r.starts_with("cargo clippy")),
        "{runs:?}"
    );
    assert_eq!(job["env"]["MISE_DISABLE_TOOLS"], "rust");
    assert_eq!(content(&contract, SCRIPT), read(ASSET));
    assert_eq!(
        actionlint(&[(
            workflow_path!("ci-testing.yml"),
            content(&contract, workflow_path!("ci-testing.yml"))
        )]),
        ""
    );
}

#[test]
fn the_store_cache_is_named_after_the_mitts_version() {
    let job = build_test(&render("mittsCi = true"));
    let cache = job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["with"]["path"] == "~/.cache/mitts")
        .expect("a step that caches the store");
    let version = PIN
        .split("version = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a version in the pin");
    // A store from another version is not reused, and an exact hit on it is never saved again, so every run would start cold.
    for key in ["key", "restore-keys"] {
        assert!(
            cache["with"][key]
                .as_str()
                .is_some_and(|k| k.contains(&format!("-{version}-"))),
            "{key}: {cache}"
        );
    }
}

#[test]
fn the_job_keeps_all_features() {
    let job = build_test(&render("mittsCi = true; features = \"all\""));
    let runs = runs(&job);
    for command in [
        "build --workspace --all-features --locked",
        "build --workspace --locked",
        "test --workspace --all-features --locked",
    ] {
        let run = format!("bash .github/scripts/mitts-or-cargo.sh {command}");
        assert!(runs.contains(&run.as_str()), "{runs:?}");
    }
}

#[test]
fn a_ci_option_that_could_change_nothing_is_an_error() {
    for (options, expected) in [
        (
            format!("{RUST}; mittsCi = true; without {{ \"rust-ci\" }}"),
            "options.mittsCi is true but options.without leaves out \"rust-ci\"",
        ),
        (
            format!("{RUST}; mittsCi = true; without {{ \"mise\" }}"),
            "options.mittsCi is true but options.without leaves out \"mise\"",
        ),
        (
            "ecosystem = \"typescript\"; skills = false; mittsCi = true".to_owned(),
            "options.mittsCi is true but options.ecosystem is \"typescript\"",
        ),
    ] {
        let err = try_render(&options).unwrap_err();
        assert!(err.contains(expected), "{options}: {err}");
    }
}
