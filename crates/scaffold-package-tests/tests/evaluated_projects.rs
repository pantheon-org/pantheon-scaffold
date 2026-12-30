//! The `evaluated-projects` builtin (#1120): the workflow and the script that list, four times a year, the outside projects that changed
//! since an issue last evaluated them. Off by default (`options.evaluatedProjects`), because it writes to the tracker, so a consumer that
//! does not opt in gets nothing. The script itself is covered by `pkl/Builtins/evaluated-projects/tests/evaluated-projects.bats`.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("repo-evaluated-projects.yml");
const SCRIPT: &str = ".github/scripts/evaluated-projects.sh";

fn try_render(options: &str) -> Result<Value, String> {
    let dir = temp_dir();
    let path = dir.path().join("evaluated-projects.pkl");
    let config = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    std::fs::write(&path, config).unwrap();
    eval(&path).map_err(|e| e.to_string())
}

fn on() -> Value {
    try_render("evaluatedProjects = true").unwrap()
}

fn file<'a>(contract: &'a Value, path: &str) -> Option<&'a Value> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
}

#[test]
fn the_default_renders_neither_file() {
    let contract = try_render("").unwrap();
    for path in [WORKFLOW, SCRIPT] {
        assert!(file(&contract, path).is_none(), "{path} is rendered");
    }
}

#[test]
fn the_option_renders_the_script_verbatim_and_executable() {
    let contract = on();
    let asset = root().join("pkl/Builtins/evaluated-projects/assets/evaluated-projects.sh");
    assert_eq!(
        content(&contract, SCRIPT),
        std::fs::read_to_string(asset).unwrap()
    );
    assert_eq!(file(&contract, SCRIPT).unwrap()["mode"], "0755");
}

#[test]
fn it_runs_on_the_first_days_of_a_quarter_and_by_hand_only() {
    let workflow = parse_yaml(content(&on(), WORKFLOW)).expect("the workflow parses");
    assert_eq!(workflow["name"], "Repo: Evaluated projects");
    assert_eq!(
        workflow["on"],
        json!({ "schedule": [{ "cron": "43 4 1-3 1,4,7,10 *" }], "workflow_dispatch": {} })
    );
}

#[test]
fn the_job_writes_issues_and_nothing_else() {
    let workflow = parse_yaml(content(&on(), WORKFLOW)).expect("the workflow parses");
    assert_eq!(workflow["permissions"], json!({}));
    let job = &workflow["jobs"]["evaluated-projects"];
    assert_eq!(
        job["permissions"],
        json!({ "contents": "read", "issues": "write" })
    );
    let steps = job["steps"].as_array().unwrap();
    assert_eq!(steps[0]["with"]["persist-credentials"], false);
    let run = steps.last().unwrap();
    assert_eq!(run["run"], format!("bash {SCRIPT}"));
    assert_eq!(
        run["env"]["FORCE"], "${{ github.event_name == 'workflow_dispatch' }}",
        "a run by hand refreshes the report of the quarter"
    );
}

#[test]
fn the_workflow_passes_actionlint() {
    assert_eq!(actionlint(&[(WORKFLOW, content(&on(), WORKFLOW))]), "");
}

#[test]
fn the_option_with_the_builtin_left_out_fails_and_names_both() {
    let error =
        try_render("evaluatedProjects = true; without { \"evaluated-projects\" }").unwrap_err();
    assert!(
        error.contains(
            "options.evaluatedProjects is true but options.without leaves out \"evaluated-projects\""
        ),
        "{error}"
    );
}
