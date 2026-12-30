//! This repository's hand-written workflows build and test the workspace through Mitts (#738, ADR-0071). Release builds, clippy,
//! `cargo mutants` and the other workflows stay on cargo.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::read;

const SCRIPT: &str = "bash .github/scripts/mitts-or-cargo.sh";
const ACTION: &str = "uses: ./.github/actions/mitts";
const WORKFLOWS: [&str; 3] = [
    workflow_path!("ci.yml"),
    workflow_path!("ci-contract-schema.yml"),
    workflow_path!("ci-features-rust.yml"),
];

/// The lines of `workflow` that run cargo to build, test or run the workspace.
fn cargo_lines(workflow: &str) -> Vec<String> {
    read(workflow)
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter(|line| {
            ["cargo build", "cargo test", "cargo run"]
                .iter()
                .any(|command| line.contains(command))
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn only_the_release_build_still_uses_cargo() {
    for workflow in WORKFLOWS {
        let left: Vec<String> = cargo_lines(workflow)
            .into_iter()
            .filter(|line| !line.contains("cargo build --release"))
            .collect();
        assert!(left.is_empty(), "{workflow}: {left:?}");
    }
}

#[test]
fn every_job_that_builds_through_mitts_installs_it_first() {
    for workflow in WORKFLOWS {
        let text = read(workflow);
        // Each job starts at a key indented by two spaces; the first chunk is the workflow's header.
        let mut jobs = vec![String::new()];
        for line in text.lines() {
            if line.starts_with("  ") && !line.starts_with("   ") && line.ends_with(':') {
                jobs.push(String::new());
            }
            let job = jobs.last_mut().expect("never empty");
            job.push_str(line);
            job.push('\n');
        }
        for job in jobs.iter().filter(|job| job.contains(SCRIPT)) {
            let install = job.find(ACTION);
            assert!(
                install.is_some_and(|at| at < job.find(SCRIPT).expect("filtered")),
                "{workflow}: {job}"
            );
        }
    }
}

#[test]
fn the_action_installs_mitts_from_the_pin_and_shares_the_store_of_the_testing_job() {
    let action = read(".github/actions/mitts/action.yml");
    assert!(action.contains(r#"mise install --locked "github:alex09x/mitts" && mise which mitts"#));
    assert!(action.contains("uses: actions/cache/restore@"), "{action}");
    // Mitts keys a unit on the incremental setting, and rust-cache turns it off in the job that saves the store.
    assert!(
        action.contains(r#"echo "CARGO_INCREMENTAL=0" >> "$GITHUB_ENV""#),
        "{action}"
    );
    // Only a runner that build-test saves no store for (not x64 Linux) saves its own.
    let save = action
        .find("uses: actions/cache@")
        .expect("a store per other runner");
    let step = &action[..save];
    assert!(
        step.ends_with("if: runner.os != 'Linux' || runner.arch != 'X64'\n      "),
        "{step}"
    );
    // The testing workflow's build-test job saves the store these jobs restore, so the two caches have the same names.
    let testing = read(workflow_path!("ci-testing.yml"));
    let names: Vec<&str> = testing
        .lines()
        .map(str::trim)
        .filter(|line| line.contains("key") && line.contains(": mitts-store-"))
        .collect();
    assert_eq!(names.len(), 2, "key and restore-keys: {names:?}");
    for name in names {
        assert_eq!(action.matches(name).count(), 2, "{name}: {action}");
    }
}
