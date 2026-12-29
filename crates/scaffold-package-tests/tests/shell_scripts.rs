//! The `shell-scripts` builtin (#1100): the workflow that lints and tests a repository's own shell scripts, the script and the bats helper
//! it uses, and the bats pin and tasks in `.mise.toml`. Off by default, so a consumer that does not set `options.shellScripts` renders
//! nothing new.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, asset_path, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("ci-shell-scripts.yml");
const SCRIPT: &str = ".github/scripts/check-shell-scripts.sh";
const HELPER: &str = "tests/shell/test_helper.bash";
const MISE_PINS: &str = ".mise.toml";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.miseFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("shell-scripts.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn render(options: &str) -> Value {
    try_render(options).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

/// The `run` line of a task in the rendered `.mise.toml`.
fn task_run(contract: &Value, task: &str) -> String {
    let pins: toml::Table = content(contract, MISE_PINS)
        .parse()
        .expect(".mise.toml parses");
    pins["tasks"][task]["run"]
        .as_str()
        .expect("the task has a run line")
        .to_owned()
}

#[test]
fn a_consumer_that_does_not_opt_in_gets_no_file_pin_or_task() {
    let contract = render("");
    for path in [WORKFLOW, SCRIPT, HELPER] {
        assert!(
            !has_file(&contract, path),
            "{path} is rendered without the option"
        );
    }
    let pins = content(&contract, MISE_PINS);
    for word in ["bats", "lint:shell", "test:shell"] {
        assert!(
            !pins.contains(word),
            ".mise.toml names {word} without the option:\n{pins}"
        );
    }
}

#[test]
fn opting_in_renders_the_workflow_the_script_the_helper_the_pin_and_both_tasks() {
    let contract = render("shellScripts = true");
    assert!(
        has_file(&contract, WORKFLOW),
        "the workflow is not rendered"
    );
    assert_eq!(mode(&contract, SCRIPT), "0755");
    for (path, asset) in [
        (SCRIPT, "check-shell-scripts.sh"),
        (HELPER, "test_helper.bash"),
    ] {
        assert_eq!(
            content(&contract, path),
            read(&asset_path(asset)),
            "{path} is its asset, verbatim"
        );
    }
    let pins: toml::Table = content(&contract, MISE_PINS)
        .parse()
        .expect(".mise.toml parses");
    for tool in ["bats", "jq", "shellcheck"] {
        assert!(pins["tools"].get(tool).is_some(), "{tool} is not pinned");
    }
    assert_eq!(
        task_run(&contract, "lint:shell"),
        "bash .github/scripts/check-shell-scripts.sh"
    );
    assert_eq!(
        task_run(&contract, "test:shell"),
        "bats --print-output-on-failure --allow-empty-suite tests/shell"
    );
}

#[test]
fn the_tools_are_pinned_when_no_other_builtin_needs_them() {
    let contract =
        render("shellScripts = true; without { \"hk\"; \"actionlint\"; \"inline-scripts\" }");
    assert!(content(&contract, MISE_PINS).contains("shellcheck = "));
}

#[test]
fn excluded_paths_reach_the_lint_task_quoted() {
    let contract = render(
        "shellScripts = true; shellScriptsExclude { \"crates/*/tests/corpus/**\"; \"a b/**\" }",
    );
    assert_eq!(
        task_run(&contract, "lint:shell"),
        "bash .github/scripts/check-shell-scripts.sh --exclude 'crates/*/tests/corpus/**' --exclude 'a b/**'"
    );
}

#[test]
fn options_that_cannot_work_are_errors_that_name_them() {
    for (options, message) in [
        (
            "shellScripts = true; without { \"shell-scripts\" }",
            "options.shellScripts is true but options.without leaves out \"shell-scripts\"",
        ),
        (
            "shellScripts = true; without { \"mise\" }",
            "options.shellScripts is true but options.without leaves out \"mise\"",
        ),
        (
            "shellScriptsExclude { \"a/**\" }",
            "options.shellScriptsExclude is set but options.shellScripts is false",
        ),
        (
            "shellScripts = true; shellScriptsExclude { \" \" }",
            "options.shellScriptsExclude has an empty entry",
        ),
        (
            "shellScripts = true; shellScriptsExclude { \"a'b\" }",
            "options.shellScriptsExclude has a quote",
        ),
    ] {
        let err = try_render(options).unwrap_err();
        assert!(err.contains(message), "{options}: {err}");
    }
}

#[test]
fn the_job_always_reports_and_runs_both_tasks_with_the_locked_tools() {
    let contract = render("shellScripts = true");
    let workflow = parse_yaml(content(&contract, WORKFLOW)).expect("the workflow parses");
    assert_eq!(workflow["name"], "CI: Shell scripts");
    let job = &workflow["jobs"]["shell-scripts"];
    assert_eq!(job["name"], "Shell scripts", "the check context");
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    for event in ["pull_request", "push"] {
        assert!(
            workflow["on"][event].get("paths").is_none(),
            "{event}: a required check must report on every pull request, so it cannot be path-filtered"
        );
    }
    let runs: Vec<&str> = job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["run"].as_str())
        .collect();
    assert!(
        runs[0].starts_with("mise install --locked\n") && runs[0].contains("mise which"),
        "{runs:?}"
    );
    assert_eq!(runs[1..], ["mise run lint:shell", "mise run test:shell"]);
}

#[test]
fn actionlint_passes_the_workflow() {
    let contract = render("shellScripts = true");
    let out = actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]);
    assert!(out.trim().is_empty(), "{out}");
}
