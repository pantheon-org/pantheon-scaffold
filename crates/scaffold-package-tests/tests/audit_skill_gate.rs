//! The grade gate of audit-skill.yml (issue #211): `options.skillGate = "regression"`, the default, fails a pull request only when it makes
//! the skill worse, and `"floor"` keeps the old bar of B whatever the base commit had. The steps' scripts are run here with bash, against a
//! stand-in auditor and a scratch git repository, so the tests check what the workflow does and not only what it says.

use scaffold_core::workflow_path;
use std::path::Path;
use std::process::Command;

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::eval;
use scaffold_package_tests::presence::config;
use serde_json::Value;

const COMPOSITION: &str = "workflows {\n  ...Builtins.standardWorkflows(options)\n}";

fn audit_skill(extra: &str) -> Value {
    let (_keep, path) = config(&[], extra, COMPOSITION, "");
    let contract = eval(&path).unwrap_or_else(|e| panic!("{extra}: {e}"));
    let file = contract["files"]
        .as_array()
        .expect("a contract has files")
        .iter()
        .find(|f| f["path"] == workflow_path!("ci-audit-skill.yml"))
        .expect("audit-skill.yml is rendered");
    parse_yaml(file["content"].as_str().unwrap()).unwrap()
}

fn steps(workflow: &Value) -> &Vec<Value> {
    workflow["jobs"]["audit"]["steps"].as_array().unwrap()
}

fn step<'a>(workflow: &'a Value, name: &str) -> Option<&'a Value> {
    steps(workflow).iter().find(|s| s["name"] == name)
}

fn run_of<'a>(workflow: &'a Value, name: &str) -> &'a str {
    step(workflow, name).unwrap_or_else(|| panic!("no step {name}"))["run"]
        .as_str()
        .unwrap()
}

/// Runs a step's script with bash -e -o pipefail, as GitHub does, and returns its exit code and output.
fn bash(script: &str, dir: &Path, env: &[(&str, &str)]) -> (i32, String) {
    let mut cmd = Command::new("bash");
    cmd.args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
        .current_dir(dir);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

fn gate(workflow: &Value, head: &str, base: &str) -> (i32, String) {
    let dir = tempfile::tempdir().unwrap();
    bash(
        run_of(workflow, "Gate on the grade"),
        dir.path(),
        &[("HEAD_GRADE", head), ("BASE_GRADE", base)],
    )
}

#[test]
fn the_default_gate_compares_with_the_base_commit() {
    let wf = audit_skill("");
    assert_eq!(
        steps(&wf)[0]["with"]["fetch-depth"],
        0,
        "the base commit must be in the checkout"
    );
    assert!(step(&wf, "Grade the skill on the base commit").is_some());
    assert!(wf["jobs"]["audit"]["timeout-minutes"].as_i64().unwrap() >= 10);
    // The gate is the last step, after the advisory output, and reads both grades from the steps before it.
    let last = steps(&wf).last().unwrap();
    assert_eq!(last["name"], "Gate on the grade");
    assert_eq!(last["env"]["HEAD_GRADE"], "${{ steps.head.outputs.grade }}");
    assert_eq!(last["env"]["BASE_GRADE"], "${{ steps.base.outputs.grade }}");
}

#[test]
fn a_skill_already_below_b_that_the_change_did_not_lower_passes_with_a_warning() {
    let wf = audit_skill("");
    let (code, out) = gate(&wf, "C", "C");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("::warning::"), "{out}");
    let (code, out) = gate(&wf, "C+", "C");
    assert_eq!(code, 0, "a raised grade passes: {out}");
}

#[test]
fn a_change_that_lowers_a_skill_below_b_fails() {
    let wf = audit_skill("");
    let (code, out) = gate(&wf, "C", "C+");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("::error::"), "{out}");
    let (code, out) = gate(&wf, "D", "A");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_new_skill_or_one_with_no_base_grade_must_reach_b() {
    let wf = audit_skill("");
    assert_eq!(gate(&wf, "C", "").0, 1);
    assert_eq!(
        gate(&wf, "?", "").0,
        1,
        "a head that could not be graded fails"
    );
    assert_eq!(gate(&wf, "B", "").0, 0);
}

#[test]
fn a_grade_of_b_or_above_passes_and_a_drop_is_only_a_warning() {
    let wf = audit_skill("");
    let (code, out) = gate(&wf, "A+", "A");
    assert_eq!((code, out.contains("::warning::")), (0, false), "{out}");
    let (code, out) = gate(&wf, "B", "A");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("fell from A to B"), "{out}");
}

#[test]
fn the_floor_gate_keeps_the_old_bar_and_grades_no_base() {
    let wf = audit_skill("skillGate = \"floor\"");
    assert!(step(&wf, "Grade the skill on the base commit").is_none());
    assert!(step(&wf, "Gate on the grade").is_none());
    assert!(steps(&wf)[0]["with"].get("fetch-depth").is_none());
    let (dir, path) = repository_with_a_skill();
    let grade = |g: &str| {
        std::fs::write(dir.path().join("skills/demo-skill/GRADE"), g).unwrap();
        bash(
            run_of(&wf, "Grade the skill"),
            dir.path(),
            &[("PATH", &path)],
        )
        .0
    };
    assert_eq!(grade("C+"), 1);
    assert_eq!(grade("B+"), 0);
}

/// A scratch repository with the skill at a first commit, and a stand-in auditor that prints the grade written in the skill's GRADE file.
fn repository_with_a_skill() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .args(args)
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(root.join("skills/demo-skill")).unwrap();
    std::fs::write(root.join("skills/demo-skill/GRADE"), "C+").unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "base"]);
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let auditor = bin.join("pantheon-skill-auditor");
    std::fs::write(
        &auditor,
        "#!/usr/bin/env bash\n[ \"$1\" = evaluate ] || exit 3\nprintf '{\"grade\":\"%s\"}\\n' \"$(cat \"$2/GRADE\")\"\n",
    )
    .unwrap();
    Command::new("chmod")
        .args(["+x", auditor.to_str().unwrap()])
        .status()
        .unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    (dir, path)
}

fn output_grade(github_output: &Path) -> String {
    std::fs::read_to_string(github_output)
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("grade=").map(str::to_owned))
        .expect("the step writes grade= to GITHUB_OUTPUT")
}

#[test]
fn the_base_step_grades_the_skill_as_the_base_commit_had_it() {
    let wf = audit_skill("");
    let (dir, path) = repository_with_a_skill();
    let root = dir.path();
    let sha = String::from_utf8(
        Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(root)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    std::fs::write(root.join("skills/demo-skill/GRADE"), "C").unwrap();
    let out_file = root.join("out.txt");
    let tmp = tempfile::tempdir().unwrap();
    let (code, out) = bash(
        run_of(&wf, "Grade the skill on the base commit"),
        root,
        &[
            ("PATH", &path),
            ("BASE_SHA", sha.trim()),
            ("GITHUB_OUTPUT", out_file.to_str().unwrap()),
            ("RUNNER_TEMP", tmp.path().to_str().unwrap()),
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(output_grade(&out_file), "C+");
}

#[test]
fn the_base_step_gives_no_grade_when_there_is_no_base_to_grade() {
    let wf = audit_skill("");
    let (dir, path) = repository_with_a_skill();
    let root = dir.path();
    for sha in ["", "0000000000000000000000000000000000000000"] {
        let out_file = root.join("out.txt");
        let tmp = tempfile::tempdir().unwrap();
        let (code, out) = bash(
            run_of(&wf, "Grade the skill on the base commit"),
            root,
            &[
                ("PATH", &path),
                ("BASE_SHA", sha),
                ("GITHUB_OUTPUT", out_file.to_str().unwrap()),
                ("RUNNER_TEMP", tmp.path().to_str().unwrap()),
            ],
        );
        assert_eq!(code, 0, "{sha}: {out}");
        assert_eq!(output_grade(&out_file), "", "{sha}");
    }
}
