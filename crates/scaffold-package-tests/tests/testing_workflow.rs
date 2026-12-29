//! options.workflowLayout["testing"] = "merged": rust-ci, inline-scripts and scaffold-check as the jobs of one workflow, `testing.yml`.
//! features/testing.feature shows the behaviour through the runner. These tests compare the merged jobs with the separate workflows, so a merge
//! cannot change a step, a job name (the required status checks), a permission or a condition without a test failing.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, jobs, root, workflow_path};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const CHECKS: [&str; 3] = ["rust-ci", "inline-scripts", "scaffold-check"];

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("testing.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn error_of(options: &str) -> String {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("testing.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).expect_err("the options are not valid")
}

fn separate(extra: &str) -> Value {
    render(&format!(
        "workflowLayout {{ [\"testing\"] = \"separate\" }}; {extra}"
    ))
}

fn merged(extra: &str) -> Value {
    render(&format!(
        "workflowLayout {{ [\"testing\"] = \"merged\" }}; {extra}"
    ))
}

/// The job ids of a workflow, without the `-cancel-run` watchers the package adds (options.cancelOnFailure).
fn own_jobs(workflow: &Value) -> Vec<&String> {
    workflow["jobs"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| *k != "changes" && !k.ends_with("-cancel-run"))
        .collect()
}

fn workflow(contract: &Value, name: &str) -> Value {
    parse_yaml(content(contract, &workflow_path(name))).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

/// The id of the job a builtin has in the merged workflow.
fn job_id(check: &str) -> &str {
    if check == "scaffold-check" {
        "check"
    } else if check == "rust-ci" {
        "build-test"
    } else {
        check
    }
}

#[test]
fn the_default_renders_testing_yml_and_none_of_the_separate_workflows() {
    let contract = render("");
    for name in CHECKS {
        assert!(!has_file(&contract, &workflow_path(name)), "{name}");
    }
    // An empty layout and a layout that says `merged` are the same render.
    let path = workflow_path!("ci-testing.yml");
    assert_eq!(content(&contract, path), content(&merged(""), path));
}

#[test]
fn a_separate_layout_renders_one_workflow_for_each_of_them() {
    let contract = separate("");
    for name in CHECKS {
        let file = if name == "ctxharness" {
            "agent-docs"
        } else {
            name
        };
        assert!(has_file(&contract, &workflow_path(file)), "{name}");
    }
    assert!(!has_file(&contract, workflow_path!("ci-testing.yml")));
}

#[test]
fn the_merged_jobs_keep_the_ids_names_and_steps_of_the_separate_workflows() {
    let apart = separate("");
    let both = merged("");
    let testing = workflow(&both, "testing");
    for check in CHECKS {
        let alone = workflow(&apart, check);
        let id = job_id(check);
        let before = &alone["jobs"][id];
        let after = &testing["jobs"][id];
        for key in ["name", "runs-on", "timeout-minutes", "steps"] {
            assert_eq!(after[key], before[key], "{check}: {key}");
        }
    }
    // The `-cancel-run` watchers (options.cancelOnFailure, tests/cancel_on_failure.rs) are not merged jobs.
    assert_eq!(own_jobs(&testing).len(), 3);
}

#[test]
fn the_merged_job_names_are_the_names_of_the_required_status_checks() {
    let names: Vec<(String, Option<String>)> =
        jobs(content(&merged(""), workflow_path!("ci-testing.yml")))
            .into_iter()
            .filter(|(id, _)| id != "changes" && !id.ends_with("-cancel-run"))
            .collect();
    let expected = [
        ("build-test", "Build, test, lint"),
        ("inline-scripts", "Inline Scripts"),
        ("check", "Scaffold check"),
    ];
    assert_eq!(
        names,
        expected
            .iter()
            .map(|(id, name)| (id.to_string(), Some(name.to_string())))
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_workflow_holds_only_read_and_keeps_the_env_of_the_scaffold_check() {
    let apart = separate("");
    let testing = workflow(&merged(""), "testing");
    assert_eq!(testing["permissions"], json!({ "contents": "read" }));
    assert!(testing.get("env").is_none(), "no workflow-level env");
    for id in ["build-test", "inline-scripts"] {
        assert_eq!(
            testing["jobs"][id]["permissions"],
            json!({ "contents": "read" }),
            "{id}"
        );
    }
    // The checks notice speaks for the scaffold check, so its job writes nothing to the pull request (#858).
    assert_eq!(
        testing["jobs"]["check"]["permissions"],
        json!({ "contents": "read" })
    );
    assert_eq!(
        testing["jobs"]["check"]["env"],
        workflow(&apart, "scaffold-check")["jobs"]["check"]["env"]
    );
}

#[test]
fn scaffold_check_keeps_its_pull_request_only_condition_and_every_job_is_gated_on_the_union() {
    let testing = workflow(&merged(""), "testing");
    let union = "needs.changes.outputs.code == 'true' || needs.changes.outputs.rust == 'true' || needs.changes.outputs.workflows == 'true' || needs.changes.outputs.deps == 'true'";
    assert_eq!(
        testing["jobs"]["check"]["if"],
        format!("({union}) && (github.event_name == 'pull_request')")
    );
    assert_eq!(testing["jobs"]["build-test"]["if"], union);
    assert_eq!(testing["jobs"]["inline-scripts"]["if"], union);
}

#[test]
fn without_scaffold_check_the_workflow_has_no_check_and_two_gated_jobs() {
    let testing = workflow(&merged("without { \"scaffold-check\" }"), "testing");
    assert!(testing["jobs"].get("check").is_none());
    let condition = testing["jobs"]["build-test"]["if"].as_str().unwrap();
    assert!(
        condition.contains("needs.changes.outputs.rust == 'true'"),
        "{condition}"
    );
    assert!(
        !condition.contains("needs.changes.outputs.code"),
        "{condition}"
    );
    assert_eq!(own_jobs(&testing).len(), 2);
}

#[test]
fn leaving_every_check_out_renders_no_testing_workflow_and_no_separate_one() {
    let contract = merged("without { \"rust-ci\"; \"inline-scripts\"; \"scaffold-check\" }");
    for name in ["testing", "rust-ci", "inline-scripts", "scaffold-check"] {
        assert!(!has_file(&contract, &workflow_path(name)), "{name}");
    }
}

/// The package serves repositories that are not Rust too: the recipe merges the checks that the ecosystem leaves present.
#[test]
fn a_repository_that_is_not_rust_merges_the_checks_it_has() {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; workflowLayout {{ [\"testing\"] = \"merged\" }} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("testing-non-rust.pkl");
    std::fs::write(&config, text).unwrap();
    let contract = eval(&config).unwrap_or_else(|e| panic!("{e}"));
    let testing = workflow(&contract, "testing");
    assert_eq!(
        own_jobs(&testing),
        ["inline-scripts", "check"],
        "no rust-ci job"
    );
    let condition = testing["jobs"]["check"]["if"].as_str().unwrap();
    assert!(
        condition.contains("&& (github.event_name == 'pull_request')"),
        "{condition}"
    );
    assert!(!has_file(&contract, workflow_path!("ci-rust.yml")));
    assert!(has_file(&contract, workflow_path!("ci-testing.yml")));
}

#[test]
fn the_merged_workflow_passes_actionlint() {
    let contract = merged("");
    let text = content(&contract, workflow_path!("ci-testing.yml"));
    assert_eq!(actionlint(&[(workflow_path!("ci-testing.yml"), text)]), "");
}

#[test]
fn a_layout_key_that_is_not_a_recipe_lists_both_recipes() {
    let error = error_of("workflowLayout { [\"test\"] = \"merged\" }");
    assert!(
        error.contains("\"test\", which is not a workflow recipe of this package version"),
        "{error}"
    );
    assert!(
        error.contains("Recipes: analysis, testing"),
        "the new recipe is listed: {error}"
    );
}

#[test]
fn dependabot_counts_the_checks_left_out_of_a_merged_workflow() {
    let entry = |contract: &Value| -> Option<Value> {
        let doc = parse_yaml(content(contract, ".github/dependabot.yml")).unwrap();
        doc["updates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["package-ecosystem"] == "github-actions")
            .cloned()
    };
    // Nothing is left out: every workflow is rendered, so there is nothing for the entry to scan.
    assert!(entry(&merged("")).is_none());
    // rust-ci is left out: its workflow is the repository's own, outside the exclude list.
    let kept = entry(&merged("without { \"rust-ci\" }")).expect("the github-actions entry");
    let excluded = kept["exclude-paths"].as_array().unwrap();
    assert!(excluded.contains(&json!(workflow_path!("ci-testing.yml"))));
    assert!(!excluded.contains(&json!(workflow_path!("ci-rust.yml"))));
}

#[test]
fn this_repository_runs_its_tests_on_a_documentation_change() {
    // Its tests read documentation, so a documentation-only change can break them (#1023). A consumer's workflow skips it.
    let contract = eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}"));
    let testing = workflow(&contract, "ci-testing");
    assert_eq!(
        testing["jobs"]["changes"]["outputs"]["docs"],
        "${{ steps.diff.outputs.docs }}"
    );
    assert_eq!(testing["jobs"]["build-test"]["name"], "Build, test, lint");
    for id in ["build-test", "inline-scripts", "check"] {
        let job = &testing["jobs"][id];
        for category in ["docs", "code"] {
            let part = format!("needs.changes.outputs.{category} == 'true'");
            assert!(job["if"].as_str().unwrap().contains(&part), "{id}: {job}");
        }
    }
    let consumer = workflow(&merged(""), "ci-testing");
    let condition = consumer["jobs"]["build-test"]["if"].as_str().unwrap();
    assert!(!condition.contains("outputs.docs"), "{condition}");
}
