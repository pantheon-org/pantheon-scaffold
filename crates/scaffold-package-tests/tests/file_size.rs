//! The `file-size` builtin (#343): the workflow that fails a pull request that grows a file past its limit, the script it runs and the
//! seeded limits. Off by default, so a consumer that does not set `options.fileSizeLimits` renders nothing new.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, asset_path, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("ci-file-size.yml");
const SCRIPT: &str = ".github/scripts/check-file-sizes.sh";
const POLICY: &str = ".github/file-size-limits.conf";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("file-size.pkl");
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

#[test]
fn a_consumer_that_does_not_opt_in_gets_nothing() {
    let contract = render("");
    for path in [WORKFLOW, SCRIPT, POLICY] {
        assert!(!has_file(&contract, path), "{path} is rendered");
    }
}

#[test]
fn opting_in_renders_the_workflow_the_script_and_a_seeded_policy() {
    let contract = render("fileSizeLimits = true");
    assert!(has_file(&contract, WORKFLOW));
    assert_eq!(mode(&contract, SCRIPT), "0755");
    assert_eq!(
        content(&contract, SCRIPT),
        read(&asset_path("check-file-sizes.sh"))
    );
    let policy = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == POLICY)
        .expect("the policy is rendered");
    assert_eq!(
        policy["class"], "seed",
        "the limits belong to the repository"
    );
    assert!(content(&contract, POLICY).contains("\n1000 **/*.rs\n"));
}

#[test]
fn the_option_with_its_builtin_left_out_is_an_error() {
    let err = try_render("fileSizeLimits = true; without { \"file-size\" }").unwrap_err();
    assert!(
        err.contains("options.fileSizeLimits is true but options.without leaves out \"file-size\""),
        "{err}"
    );
}

#[test]
fn the_job_runs_on_every_pull_request_against_the_first_parent() {
    let contract = render("fileSizeLimits = true");
    let workflow = parse_yaml(content(&contract, WORKFLOW)).expect("the workflow parses");
    assert_eq!(workflow["name"], "CI: File size");
    let job = &workflow["jobs"]["file-size"];
    assert_eq!(job["name"], "File Size", "the check context");
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    assert!(workflow["on"].get("push").is_none(), "a push has no base");
    assert!(
        workflow["on"]["pull_request"].get("paths").is_none(),
        "a required check must report on every pull request"
    );
    assert_eq!(job["steps"][0]["with"]["fetch-depth"], 2);
    assert_eq!(
        job["steps"][1]["run"],
        "bash .github/scripts/check-file-sizes.sh HEAD^1"
    );
}

#[test]
fn actionlint_passes_the_workflow() {
    let contract = render("fileSizeLimits = true");
    let out = actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]);
    assert!(out.trim().is_empty(), "{out}");
}
