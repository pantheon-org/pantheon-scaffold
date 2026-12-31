//! The `issue-field-variables` builtin (#1167): the script and the mise task that set the repository variables with the ids of the
//! Priority and Effort issue fields. Off by default (`options.issueFieldVariables`), so a consumer that does not opt in gets nothing. The
//! script itself is covered by `pkl/Builtins/issue-field-variables/tests/issue-field-variables.bats`.

use scaffold_package_tests::pkg::{asset_path, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const SCRIPT: &str = ".github/scripts/issue-field-variables.sh";
const TASK: &str = "issue-fields:variables";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.miseFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("issue-field-variables.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn task(tasks: &toml::Table) -> Option<&toml::Value> {
    tasks.get("tasks")?.get(TASK)
}

fn mise(contract: &Value) -> toml::Table {
    content(contract, ".mise.toml")
        .parse()
        .expect(".mise.toml parses")
}

#[test]
fn the_default_renders_no_script_and_no_task() {
    let contract = try_render("").unwrap();
    let files = contract["files"].as_array().unwrap();
    assert!(files.iter().all(|f| f["path"] != SCRIPT));
    assert!(task(&mise(&contract)).is_none());
}

#[test]
fn the_option_renders_the_script_verbatim_and_the_task_that_runs_it() {
    let contract = try_render("issueFieldVariables = true").unwrap();
    assert_eq!(
        content(&contract, SCRIPT),
        read(&asset_path("issue-field-variables.sh"))
    );
    assert_eq!(mode(&contract, SCRIPT), "0755");
    let tasks = mise(&contract);
    assert_eq!(
        task(&tasks).expect("the task")["run"].as_str(),
        Some("bash .github/scripts/issue-field-variables.sh")
    );
}

/// This repository renders no `.mise.toml`, so its `mise.toml` holds a copy of the task.
#[test]
fn this_repository_holds_the_same_task() {
    let own: toml::Table = std::fs::read_to_string(root().join("mise.toml"))
        .unwrap()
        .parse()
        .expect("mise.toml parses");
    let rendered = mise(&try_render("issueFieldVariables = true").unwrap());
    assert!(task(&own).is_some());
    assert_eq!(task(&own), task(&rendered));
}

#[test]
fn the_option_with_a_builtin_it_needs_left_out_fails_and_names_both() {
    for builtin in ["issue-field-variables", "mise"] {
        let error = try_render(&format!(
            "issueFieldVariables = true; without {{ \"{builtin}\" }}"
        ))
        .unwrap_err();
        assert!(
            error.contains(&format!(
                "options.issueFieldVariables is true but options.without leaves out \"{builtin}\""
            )),
            "{error}"
        );
    }
}
