//! This repository runs its workspace tests with cargo-nextest (ADR-0073, #849): in the local task, the pre-push hook and CI. nextest
//! runs no doctests, so `cargo test --doc` stays beside it. The feature harness, the contract guard and `cargo mutants` stay on cargo.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::read;

const SCRIPT: &str = "bash .github/scripts/mitts-or-cargo.sh";
const WORKSPACE: &str = "--workspace --exclude scaffold-features --locked";

#[test]
fn every_workspace_test_run_uses_nextest_and_still_runs_the_doctests() {
    for file in ["mise.toml", "hk.pkl", workflow_path!("ci-testing.yml")] {
        let text = read(file);
        for command in ["nextest run", "test --doc"] {
            let run = format!("{SCRIPT} {command} {WORKSPACE}");
            assert!(text.contains(&run), "{file} does not run `{run}`");
        }
        assert!(
            !text.contains(&format!("{SCRIPT} test {WORKSPACE}")),
            "{file} still runs the workspace tests with cargo test"
        );
    }
}

#[test]
fn nextest_is_pinned_and_locked() {
    for file in ["mise.toml", "mise.lock"] {
        assert!(
            read(file).contains("aqua:nextest-rs/nextest/cargo-nextest"),
            "{file}"
        );
    }
}

#[test]
fn a_hung_test_is_stopped_and_the_tests_that_share_a_package_build_run_one_at_a_time() {
    let config: toml::Table = read(".config/nextest.toml").parse().expect("parses");
    let default = &config["profile"]["default"];
    assert_eq!(default["slow-timeout"]["period"].as_str(), Some("60s"));
    assert_eq!(
        default["slow-timeout"]["terminate-after"].as_integer(),
        Some(3)
    );
    assert_eq!(default["fail-fast"].as_bool(), Some(false));
    assert_eq!(
        config["test-groups"]["package-build"]["max-threads"].as_integer(),
        Some(1)
    );
    let group = &default["overrides"][0];
    assert_eq!(group["test-group"].as_str(), Some("package-build"));
    assert_eq!(
        group["filter"].as_str(),
        Some("package(scaffold-package-tests) & binary(package_uri)")
    );
    let heavy = &default["overrides"][1];
    assert_eq!(heavy["threads-required"].as_str(), Some("num-test-threads"));
    assert_eq!(heavy["priority"].as_integer(), Some(100));
    assert_eq!(
        heavy["filter"].as_str(),
        Some("package(scaffold-package-tests) & binary(pin_update_chain)")
    );
}
