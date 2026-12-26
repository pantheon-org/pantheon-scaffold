//! The `codeql` builtin (issue #212): GitHub CodeQL code scanning, opt-in through `options.codeql`. One `analyze` job for the language of the
//! ecosystem, the same on every pull request and push to main (the `code_scanning` merge protection needs matching configurations), plus a
//! weekly run. Rust has no CodeQL support, so the option is an error there.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, paths, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("scan-codeql.yml");

fn config(ecosystem: &str, options: &str) -> String {
    let toolchain = if ecosystem == "rust" {
        "toolchain = \"1.96.1\";"
    } else {
        ""
    };
    format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"{ecosystem}\"; {toolchain} skills = false; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n",
        root = root().to_string_lossy()
    )
}

fn try_render(ecosystem: &str, options: &str) -> Result<Value, String> {
    let dir = temp_dir();
    let path = dir.path().join("codeql.pkl");
    std::fs::write(&path, config(ecosystem, options)).unwrap();
    eval(&path)
}

fn render(ecosystem: &str, options: &str) -> Value {
    try_render(ecosystem, options).unwrap_or_else(|e| panic!("{ecosystem} {options}: {e}"))
}

fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, WORKFLOW)).expect("the workflow parses")
}

fn pin(name: &str) -> String {
    let text = read("pkl/Pins.pkl");
    let line = text
        .lines()
        .find(|l| l.starts_with(&format!("{name}: Pin")))
        .unwrap_or_else(|| panic!("Pins.pkl has {name}"));
    let field = |key: &str| {
        let after = line.split(&format!("{key} = \"")).nth(1).expect("a field");
        after.split('"').next().unwrap().to_owned()
    };
    format!("{}@{}", field("action"), field("sha"))
}

#[test]
fn it_renders_nothing_until_the_option_is_on() {
    for ecosystem in ["typescript", "python", "go", "rust"] {
        let got = paths(&render(ecosystem, ""));
        assert!(!got.iter().any(|p| p == WORKFLOW), "{ecosystem}: {got:?}");
    }
}

#[test]
fn each_ecosystem_gets_its_own_language_and_build_mode() {
    for (ecosystem, language, mode) in [
        ("typescript", "javascript-typescript", "none"),
        ("python", "python", "none"),
        ("go", "go", "autobuild"),
    ] {
        let wf = workflow(&render(ecosystem, "codeql = true"));
        let steps = wf["jobs"]["analyze"]["steps"].as_array().unwrap();
        let init = steps
            .iter()
            .find(|s| s["name"] == "Initialize CodeQL")
            .unwrap();
        assert_eq!(init["with"]["languages"], language);
        assert_eq!(init["with"]["build-mode"], mode);
        assert_eq!(init["uses"], pin("codeqlInit"));
        let analyze = steps.iter().find(|s| s["name"] == "Analyze").unwrap();
        assert_eq!(analyze["with"]["category"], format!("/language:{language}"));
        assert_eq!(analyze["uses"], pin("codeqlAnalyze"));
        let go_setup = steps.iter().any(|s| s["name"] == "Set up Go");
        assert_eq!(go_setup, ecosystem == "go", "{ecosystem}");
    }
}

#[test]
fn it_runs_on_pull_requests_pushes_to_main_and_weekly_with_no_path_filter() {
    let wf = workflow(&render("typescript", "codeql = true"));
    let mut keys: Vec<&str> = wf["on"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["pull_request", "push", "schedule"]);
    assert!(wf["on"]["pull_request"]["paths"].is_null());
    assert!(wf["on"]["push"]["paths"].is_null());
    assert_eq!(wf["on"]["push"]["branches"], json!(["main"]));
}

#[test]
fn the_job_holds_the_three_permissions_codeql_needs_and_the_workflow_only_reads_contents() {
    let wf = workflow(&render("typescript", "codeql = true"));
    assert_eq!(wf["permissions"], json!({ "contents": "read" }));
    assert_eq!(
        wf["jobs"]["analyze"]["permissions"],
        json!({ "contents": "read", "security-events": "write", "actions": "read" })
    );
}

#[test]
fn the_checkout_keeps_no_credentials_and_a_private_repository_is_warned() {
    let wf = workflow(&render("typescript", "codeql = true"));
    let steps = wf["jobs"]["analyze"]["steps"].as_array().unwrap();
    assert_eq!(steps[0]["with"]["persist-credentials"], false);
    assert_eq!(steps[1]["if"], "github.event.repository.private");
    assert!(
        steps[1]["run"]
            .as_str()
            .unwrap()
            .contains("Advanced Security")
    );
}

#[test]
fn the_workflow_passes_actionlint_for_every_language() {
    for ecosystem in ["typescript", "python", "go"] {
        let contract = render(ecosystem, "codeql = true");
        let out = actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]);
        assert_eq!(out, "", "{ecosystem}: {out}");
    }
}

#[test]
fn rust_and_a_left_out_builtin_are_errors() {
    let rust = try_render("rust", "codeql = true").expect_err("rust has no CodeQL");
    assert!(rust.contains("CodeQL has no Rust support"), "{rust}");
    let out = try_render("typescript", r#"codeql = true; without { "codeql" }"#)
        .expect_err("the option needs its builtin");
    assert!(out.contains("leaves out \"codeql\""), "{out}");
}
