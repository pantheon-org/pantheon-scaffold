//! The `rust-nextest` builtin (#507, ADR-0073): the `rust-ci` Test step under cargo-nextest, installed with mise from
//! `.scaffold/mise/`. Off by default, so a consumer that does not set `options.rustNextest` renders nothing new.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const RUST_CI: &str = workflow_path!("ci-rust.yml");
const CONFIG: &str = ".scaffold/mise/mise.toml";
const LOCK: &str = ".scaffold/mise/mise.lock";
const NEXTEST: &str = ".github/nextest.toml";
const SCRIPT: &str = ".github/scripts/cargo-nextest.sh";
const CHANGED: &str = ".github/scripts/changed-paths.sh";
const TOOL: &str = "aqua:nextest-rs/nextest/cargo-nextest";
const RUST: &str = "ecosystem = \"rust\"; toolchain = \"1.96.1\"";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; skills = false; binary = false; {options}; workflowLayout {{ [\"analysis\"] = \"separate\"; [\"testing\"] = \"separate\" }} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.baseFiles(options); ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("rust-nextest.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn render(options: &str) -> Value {
    try_render(options).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn file<'a>(contract: &'a Value, path: &str) -> Option<&'a Value> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
}

#[test]
fn a_consumer_that_does_not_opt_in_keeps_cargo_test_and_gets_nothing_new() {
    let contract = render(RUST);
    let job = content(&contract, RUST_CI);
    assert!(job.contains("cargo test --workspace --locked"), "{job}");
    assert!(!job.contains("nextest"), "{job}");
    assert!(file(&contract, SCRIPT).is_none());
    assert!(file(&contract, NEXTEST).is_none());
    assert!(!content(&contract, CONFIG).contains("nextest"));
    assert!(!content(&contract, CHANGED).contains("nextest"));
}

#[test]
fn opting_in_installs_nextest_from_the_lock_and_runs_the_script() {
    let contract = render(&format!("{RUST}; rustNextest = true"));
    let job = content(&contract, RUST_CI);
    assert!(job.contains(&format!("install --locked {TOOL}")), "{job}");
    assert!(job.contains("\"$GITHUB_PATH\""), "{job}");
    let run = "bash .github/scripts/cargo-nextest.sh --workspace --locked";
    assert!(job.contains(run), "{job}");
    assert!(!job.contains("cargo test"), "{job}");
    assert!(!job.contains("CARGO_RUNNER"), "{job}");
    assert!(content(&contract, CONFIG).contains(&format!("\"{TOOL}\" = \"")));
    let lock = content(&contract, LOCK);
    for platform in ["linux-x64", "linux-arm64"] {
        let block = format!("[tools.\"{TOOL}\".\"platforms.{platform}\"]\nchecksum = \"sha256:");
        assert!(lock.contains(&block), "{lock}");
    }
}

#[test]
fn the_nextest_config_is_a_seed_with_a_limit_per_test() {
    let contract = render(&format!("{RUST}; rustNextest = true"));
    assert_eq!(file(&contract, NEXTEST).unwrap()["class"], "seed");
    let config: toml::Table = content(&contract, NEXTEST).parse().expect("parses");
    let default = &config["profile"]["default"];
    assert_eq!(default["slow-timeout"]["period"].as_str(), Some("60s"));
    assert_eq!(
        default["slow-timeout"]["terminate-after"].as_integer(),
        Some(3)
    );
    assert_eq!(default["fail-fast"].as_bool(), Some(false));
    let changed = content(&contract, CHANGED);
    assert!(changed.contains(r"\.github/nextest\.toml$"), "{changed}");
}

#[test]
fn all_features_and_mitts_are_kept() {
    let contract = render(&format!(
        "{RUST}; rustNextest = true; features = \"all\"; mittsCi = true"
    ));
    let job = content(&contract, RUST_CI);
    let run = "CARGO_RUNNER='bash .github/scripts/mitts-or-cargo.sh' bash .github/scripts/cargo-nextest.sh --workspace --all-features --locked";
    assert!(job.contains(run), "{job}");
}

#[test]
fn the_option_is_refused_where_it_cannot_work() {
    let err = try_render("ecosystem = \"typescript\"; rustNextest = true").unwrap_err();
    assert!(
        err.contains("options.rustNextest is true but options.ecosystem is \"typescript\""),
        "{err}"
    );
    for left_out in ["rust-nextest", "rust-ci"] {
        let err = try_render(&format!(
            "{RUST}; rustNextest = true; without {{ \"{left_out}\" }}"
        ))
        .unwrap_err();
        let expected =
            format!("options.rustNextest is true but options.without leaves out \"{left_out}\"");
        assert!(err.contains(&expected), "{err}");
    }
}
