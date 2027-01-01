//! This repository's own `hk.pkl` (hand-written, not rendered) runs the Rust checks the hk Builtin gives a consumer, so a formatting, lint,
//! test or mutation failure is found before the push and not by CI. It mirrors the Builtin's `rustfmt` and `clippy` steps, runs the
//! workspace tests without `scaffold-features`, and runs the mutation job's commands through `.github/scripts/run-mutation-tests.sh` on
//! the branch diff (`.agents/rules/validation.md`).

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, read, render};
use scaffold_package_tests::presence::render as render_composition;

fn own() -> String {
    read("hk.pkl")
}

fn shared() -> String {
    content(&render("hk"), ".github/hk.shared.pkl").to_owned()
}

/// The text from the line that starts `local <name> = new Mapping` to the first closing brace at column 0.
fn mapping(text: &str, name: &str) -> String {
    let start = format!("local {name} = new Mapping");
    let mut body = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with(&start) {
            inside = true;
        }
        if inside {
            body.push(line);
            if line == "}" {
                break;
            }
        }
    }
    assert!(!body.is_empty(), "no `{start}` in hk.pkl");
    body.join("\n")
}

#[test]
fn pre_commit_formats_rust_with_the_builtins_rustfmt_step() {
    let pre = mapping(&own(), "preCommit");
    assert!(pre.contains(r#"["rustfmt"]"#), "{pre}");
    assert!(pre.contains(r#"glob = List("*.rs")"#), "{pre}");
    assert!(
        pre.contains(r#"check = "cargo fmt --all --check""#),
        "{pre}"
    );
    assert!(pre.contains(r#"fix = "cargo fmt --all""#), "{pre}");
    // The same commands as the Builtin, so the two cannot say different things.
    let builtin = shared();
    assert!(builtin.contains(r#"check = "cargo fmt --all --check""#));
    assert!(builtin.contains(r#"fix = "cargo fmt --all""#));
}

#[test]
fn a_pre_push_hook_runs_clippy_as_the_builtin_does_without_all_features() {
    let own = own();
    let push = mapping(&own, "prePush");
    assert!(push.contains(r#"["clippy"]"#), "{push}");
    assert!(
        push.contains(r#"glob = List("*.rs", "Cargo.toml", "Cargo.lock")"#),
        "{push}"
    );
    assert!(
        push.contains(
            r#"check = "cargo clippy --workspace --all-targets --locked -- -W clippy::cognitive_complexity -W clippy::too_many_lines -W clippy::too_many_arguments -W clippy::type_complexity -D warnings""#
        ),
        "{push}"
    );
    assert!(
        own.contains(r#"["pre-push"]"#) && own.contains("steps = prePush"),
        "hk.pkl wires no pre-push hook"
    );
    assert!(
        shared().contains(
            r#"check = "cargo clippy --workspace --all-targets --locked -- -D warnings""#
        ),
        "the Builtin's clippy command changed: update hk.pkl to match"
    );
    assert!(
        content(&render("hk-all"), ".github/hk.shared.pkl").contains(
            r#"check = "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings""#
        ),
        "the Builtin's all-features clippy command changed"
    );
    let with_complexity = render_composition(&[], "rustComplexity = true");
    assert!(
        with_complexity[".github/hk.shared.pkl"].contains(
            r#"check = "cargo clippy --workspace --all-targets --locked -- -W clippy::cognitive_complexity -W clippy::too_many_lines -W clippy::too_many_arguments -W clippy::type_complexity -D warnings""#
        ),
        "the Builtin's rustComplexity clippy command changed: update hk.pkl to match"
    );
    let all = render_composition(&[], "rustComplexity = true; features = \"all\"");
    assert!(
        all[".github/hk.shared.pkl"].contains(
            r#"check = "cargo clippy --workspace --all-targets --all-features --locked -- -W clippy::cognitive_complexity -W clippy::too_many_lines -W clippy::too_many_arguments -W clippy::type_complexity -D warnings""#
        ),
        "the Builtin's all-features rustComplexity clippy command changed"
    );
}

#[test]
fn the_pre_push_hook_runs_the_workspace_tests_without_scaffold_features() {
    let push = mapping(&own(), "prePush");
    assert!(push.contains(r#"["test"]"#), "{push}");
    assert!(
        push.contains(
            "env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE -u GIT_COMMON_DIR -u GIT_OBJECT_DIRECTORY -u GIT_ALTERNATE_OBJECT_DIRECTORIES -u GIT_QUARANTINE_PATH -u GIT_PREFIX -u GIT_CONFIG_PARAMETERS bash -c 'bash .github/scripts/mitts-or-cargo.sh nextest run --config-file .github/nextest.toml --workspace --exclude scaffold-features --locked && bash .github/scripts/mitts-or-cargo.sh test --doc --workspace --exclude scaffold-features --locked'"
        ),
        "the hook must clear the hook's GIT_* variables before running the tests: {push}"
    );
    assert!(
        render_composition(&[], "mittsHook = true")[".github/hk.shared.pkl"].contains(
            r#"check = "bash .github/scripts/mitts-or-cargo.sh test --workspace --locked""#
        ),
        "the Builtin's Mitts test command changed: update hk.pkl to match"
    );
    assert!(
        read(".scaffold.pkl").contains("\n  mittsHook = true\n"),
        ".scaffold.pkl does not turn on mittsHook, so the script hk.pkl runs is not rendered"
    );
    assert!(
        read(".agents/rules/validation.md")
            .contains("cargo nextest run --workspace --exclude scaffold-features --locked"),
        "validation.md changed the test command: update hk.pkl to match"
    );
}

#[test]
fn the_pre_push_hook_runs_the_tests_for_a_documentation_change() {
    // Tests read AGENTS.md, the agent rules and skills, and pages and data under docs/ (#1023).
    let push = mapping(&own(), "prePush");
    let test = &push[push.find(r#"["test"]"#).expect("a test step")..];
    let glob = test
        .lines()
        .find(|line| line.trim_start().starts_with("glob = "))
        .expect("the test step has a glob");
    for pattern in [r#""*.md""#, r#""docs/**""#] {
        assert!(glob.contains(pattern), "no {pattern} in {glob}");
    }
}

#[test]
fn the_pre_push_hook_serialises_the_cargo_stages() {
    assert!(
        own().contains("\njobs = 1\n"),
        "hk.pkl must run clippy, tests and mutation one at a time"
    );
}

#[test]
fn the_pre_push_hook_runs_mutation_testing_through_the_bounded_script() {
    let push = mapping(&own(), "prePush");
    let script = read(".github/scripts/run-mutation-tests.sh");
    assert!(push.contains(r#"["mutation"]"#), "{push}");
    assert!(
        push.contains(r#"glob = List("*.rs", "Cargo.toml", "Cargo.lock", ".cargo/mutants.toml")"#),
        "{push}"
    );
    assert!(
        push.contains(r#"check = "bash .github/scripts/run-mutation-tests.sh""#),
        "{push}"
    );
    for expected in [
        "crates/scaffold-core/src crates/scaffold-cli/src crates/scaffold-release/src .cargo/mutants.toml",
        "nice -n 19",
        "taskpolicy -b",
        "--jobs 1",
        "--jobserver-tasks",
        "pantheon-scaffold-mutation.lock",
        "another mutation run is active",
        "cargo-mutants 27.1.0 is not on the PATH",
        "cargo install cargo-mutants --version 27.1.0 --locked",
        "--package scaffold-core --features schema",
        "--package scaffold-cli --package scaffold-release",
        "--in-diff \"$tmp\"",
        "crates/scaffold-core/src/",
        "crates/scaffold-cli/src/",
        "crates/scaffold-release/src/",
        "git diff origin/main...HEAD > \"$tmp\"",
    ] {
        assert!(
            script.contains(expected),
            "run-mutation-tests.sh must contain {expected:?}: {script}"
        );
    }
    let ci = read(workflow_path!("ci.yml"));
    assert!(
        ci.contains("cargo mutants --package scaffold-core --features schema --jobs 2 --in-diff"),
        "the Mutation tests job changed: update run-mutation-tests.sh to match"
    );
    assert!(
        ci.contains(
            "cargo mutants --package scaffold-cli --package scaffold-release --jobs 2 --in-diff"
        ),
        "the Mutation tests job changed: update run-mutation-tests.sh to match"
    );
    assert!(
        script.contains("cargo-mutants 27.1.0"),
        "the hook must name the version CI pins: {script}"
    );
}

#[test]
fn the_pre_push_hook_runs_the_branch_check_the_pr_issue_builtin_renders() {
    // hk.pkl is hand-written here, so this is what keeps its step saying what the Builtin gives a consumer (`options.prIssue`).
    let push = mapping(&own(), "prePush");
    assert!(push.contains(r#"["issue-branch"]"#), "{push}");
    assert!(
        push.contains(r#"check = "bash .github/scripts/check-branch-issue.sh""#),
        "{push}"
    );
    let with_pr_issue = render_composition(&[], "prIssue = true");
    let with_pr = &with_pr_issue[".github/hk.shared.pkl"];
    assert!(with_pr.contains(r#"["issue-branch"]"#), "{with_pr}");
    assert!(
        with_pr.contains(r#"check = "bash .github/scripts/check-branch-issue.sh""#),
        "the Builtin's pre-push step changed: update hk.pkl to match"
    );
    assert!(
        !shared().contains("issue-branch"),
        "the Builtin's step is no longer gated on options.prIssue"
    );
}

#[test]
fn the_pre_push_hook_grades_the_shared_skills_with_the_ci_script() {
    // The `Audit skills` job of ci.yml is the gate; the hook gives the same answer before the push (#228).
    let own = own();
    let push = mapping(&own, "prePush");
    assert!(push.contains(r#"["skills-audit"]"#), "{push}");
    assert!(
        push.contains(r#"glob = List(".agents/skills/**")"#),
        "{push}"
    );
    assert!(
        push.contains("bash .github/scripts/audit-skills.sh"),
        "the hook must run the script the CI job runs: {push}"
    );
    assert!(
        read(workflow_path!("ci.yml")).contains("bash .github/scripts/audit-skills.sh"),
        "the CI job no longer runs audit-skills.sh: update hk.pkl to match"
    );
    let pre = mapping(&own, "preCommit");
    assert!(
        !pre.contains("audit-skills.sh"),
        "grading is a pre-push step: {pre}"
    );
}

#[test]
fn the_skills_audit_step_skips_with_a_message_when_the_auditor_cannot_run() {
    // The auditor is not pinned in mise.toml (docs/agent-skills.md), so a missing binary, or a mise shim with no version, must not
    // block a push: CI is the gate. The probe lives in audit-skills.sh behind AUDIT_SKIP_UNAVAILABLE=1 (#658).
    let push = mapping(&own(), "prePush");
    assert!(
        push.contains("AUDIT_SKIP_UNAVAILABLE=1 bash .github/scripts/audit-skills.sh"),
        "{push}"
    );
    let script = read(".github/scripts/audit-skills.sh");
    assert!(
        script.contains("pantheon-skill-auditor --version"),
        "{script}"
    );
    assert!(
        script.contains("skipping"),
        "the skip must say so: {script}"
    );
}

#[test]
fn the_pre_push_hook_runs_the_branch_skew_check_the_branch_skew_builtin_renders() {
    // hk.pkl is hand-written here, so this keeps its step saying what the Builtin gives a consumer (issue #344).
    let push = mapping(&own(), "prePush");
    assert!(push.contains(r#"["branch-skew"]"#), "{push}");
    assert!(
        push.contains(r#"check = "bash .github/scripts/check-branch-skew.sh""#),
        "{push}"
    );
    assert!(
        shared().contains(r#"check = "bash .github/scripts/check-branch-skew.sh""#),
        "the Builtin's pre-push step changed: update hk.pkl to match"
    );
    assert!(
        !render_composition(&["branch-skew"], "")[".github/hk.shared.pkl"].contains("branch-skew"),
        "the Builtin's step is no longer gated on the branch-skew builtin"
    );
}
