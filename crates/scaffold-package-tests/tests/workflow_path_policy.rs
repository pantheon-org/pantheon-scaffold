//! Issue #206: every rendered workflow has a changed-path policy, or a header that says why it runs on every change. A required check
//! must keep its workflow trigger and gate at the job level, because a workflow skipped by `on.pull_request.paths` creates no check run.
//! `options.alwaysRun` turns a workflow's policy off, and a merged recipe unions the path sets of its jobs.

use scaffold_core::paths::WORKFLOWS_PREFIX;
use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, mode, root, workflow_path};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

/// The path policy of each separate workflow is what these tests read, so a test that does not choose a layout gets `separate`.
fn render(options: &str) -> Result<Value, String> {
    let layout = if options.contains("workflowLayout") {
        ""
    } else {
        "workflowLayout { [\"analysis\"] = \"separate\"; [\"testing\"] = \"separate\" }"
    };
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false; {options}; {layout} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.baseFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("path-policy.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn ok(options: &str) -> Value {
    render(options).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn err(options: &str) -> String {
    render(options).expect_err("the options are not valid")
}

fn workflow(contract: &Value, name: &str) -> Value {
    parse_yaml(content(contract, &workflow_path(name))).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn trigger_has_paths(doc: &Value) -> bool {
    for event in ["pull_request", "pull_request_target"] {
        if let Some(trigger) = doc["on"].get(event) {
            for key in ["paths", "paths-ignore"] {
                if trigger
                    .get(key)
                    .is_some_and(|v| v.as_array().is_none_or(|l| !l.is_empty()))
                {
                    return true;
                }
            }
        }
    }
    false
}

fn gated_jobs(doc: &Value) -> Vec<&str> {
    doc["jobs"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(id, job)| {
            *id != "changes"
                && !id.ends_with("-cancel-run")
                && job["needs"]
                    .as_array()
                    .is_some_and(|needs| needs.iter().any(|n| n == "changes"))
        })
        .map(|(id, _)| id.as_str())
        .collect()
}

fn is_gated(doc: &Value) -> bool {
    doc["jobs"].get("changes").is_some()
        && !gated_jobs(doc).is_empty()
        && gated_jobs(doc).iter().all(|id| {
            doc["jobs"][id]["if"]
                .as_str()
                .is_some_and(|cond| cond.contains("needs.changes.outputs."))
        })
}

#[test]
fn every_pull_request_workflow_has_a_path_policy_or_explains_why_it_runs_on_every_change() {
    let contract = ok(
        "prIssue = true; actionsLock = true; conflictMarkers = true; shellScripts = true; miseTasks { new { name = \"lint\" } }",
    );
    for file in contract["files"].as_array().unwrap() {
        let path = file["path"].as_str().unwrap();
        if !path.starts_with(WORKFLOWS_PREFIX) || !path.ends_with(".yml") {
            continue;
        }
        let text = file["content"].as_str().unwrap();
        let doc = parse_yaml(text).unwrap_or_else(|e| panic!("{path}: {e}"));
        let runs_on_pr = doc["on"].get("pull_request").is_some()
            || doc["on"].get("pull_request_target").is_some();
        if !runs_on_pr {
            continue;
        }
        let header: String = text
            .lines()
            .take_while(|l| l.starts_with('#') || l.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let has_policy =
            trigger_has_paths(&doc) || is_gated(&doc) || header.contains("Runs on every change");
        assert!(
            has_policy,
            "{path} triggers on pull requests with no path policy and no `Runs on every change` header:\n{text}"
        );
    }
}

#[test]
fn the_required_workflows_stay_triggered_and_gate_their_jobs_at_the_job_level() {
    let contract = ok("");
    let checks = [
        ("rust-ci", "build-test", "Build, test, lint"),
        ("cargo-deny", "cargo-deny", "Cargo Deny"),
        ("zizmor", "zizmor", "zizmor"),
        ("agnix", "agnix", "agnix"),
        ("aislop", "quality-gate", "aislop quality gate"),
        ("plumber", "plumber", "Plumber Score"),
        ("scaffold-check", "check", "Scaffold check"),
        ("inline-scripts", "inline-scripts", "Inline Scripts"),
    ];
    for (workflow_name, job_id, context) in checks {
        let doc = workflow(&contract, workflow_name);
        assert!(
            !trigger_has_paths(&doc),
            "{workflow_name}: a required check must not use on.pull_request.paths"
        );
        assert_eq!(doc["jobs"][job_id]["name"], context, "{workflow_name}");
        assert!(
            is_gated(&doc),
            "{workflow_name}: the job must gate through the changes classifier"
        );
        let needs = doc["jobs"][job_id]["needs"].as_array().unwrap();
        assert!(needs.iter().any(|n| n == "changes"), "{workflow_name}");
    }
    // The title check reads no files, so it runs on every pull request and has no classifier.
    let title = workflow(&contract, "conventional-commits");
    assert!(!trigger_has_paths(&title));
    assert!(title["jobs"].get("changes").is_none());
    assert!(
        content(&contract, workflow_path!("pr-conventional-commits.yml"))
            .contains("Runs on every change")
    );
}

#[test]
fn each_gated_job_uses_the_categories_of_its_tool() {
    let contract = ok("");
    let expected = [
        ("rust-ci", "build-test", "rust"),
        ("cargo-deny", "cargo-deny", "deps"),
        ("zizmor", "zizmor", "workflows"),
        ("agnix", "agnix", "skills"),
        ("aislop", "quality-gate", "code"),
        ("plumber", "plumber", "workflows"),
        ("scaffold-check", "check", "code"),
        ("inline-scripts", "inline-scripts", "workflows"),
    ];
    for (name, job_id, category) in expected {
        let doc = workflow(&contract, name);
        let condition = doc["jobs"][job_id]["if"].as_str().unwrap();
        assert!(
            condition.contains(&format!("needs.changes.outputs.{category} == 'true'")),
            "{name}: {condition}"
        );
        let changes = &doc["jobs"]["changes"];
        assert_eq!(changes["name"], "Changed paths");
        assert!(
            changes["outputs"][category].is_string(),
            "{name}: the classifier declares the {category} output"
        );
        assert!(changes["steps"].as_array().unwrap().iter().any(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("bash .github/scripts/changed-paths.sh"))
        }));
    }
}

#[test]
fn the_classifier_script_is_rendered_executable_and_every_gated_workflow_passes_actionlint() {
    let contract = ok("workflowLayout { [\"analysis\"] = \"merged\"; [\"testing\"] = \"merged\" }");
    assert_eq!(mode(&contract, ".github/scripts/changed-paths.sh"), "0755");
    assert_eq!(
        content(&contract, ".github/scripts/changed-paths.sh"),
        std::fs::read_to_string(root().join("pkl/Builtins/changed-paths.sh")).unwrap()
    );
    let workflows: Vec<(&str, &str)> = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["path"].as_str().unwrap().starts_with(WORKFLOWS_PREFIX))
        .map(|f| (f["path"].as_str().unwrap(), f["content"].as_str().unwrap()))
        .collect();
    assert_eq!(actionlint(&workflows), "");
}

#[test]
fn always_run_removes_the_job_gating_or_the_workflow_path_filter() {
    let separate = ok("alwaysRun { \"rust-ci\"; \"aislop\"; \"commit-types\" }");
    for name in ["rust-ci", "aislop"] {
        let doc = workflow(&separate, name);
        assert!(doc["jobs"].get("changes").is_none(), "{name}");
        assert!(!is_gated(&doc), "{name}");
        let job = if name == "rust-ci" {
            "build-test"
        } else {
            "quality-gate"
        };
        assert!(doc["jobs"][job].get("if").is_none(), "{name}");
    }
    let commit_types = workflow(&separate, "commit-types");
    assert!(commit_types["on"]["pull_request"].get("paths").is_none());
    assert!(commit_types["on"]["push"].get("paths").is_none());
    let merged = ok("alwaysRun { \"analysis\" }; workflowLayout { [\"analysis\"] = \"merged\" }");
    let analysis = workflow(&merged, "analysis");
    assert!(analysis["jobs"].get("changes").is_none());
    assert!(
        !analysis["jobs"]["zizmor"]["if"]
            .as_str()
            .unwrap_or("")
            .contains("needs.changes")
    );
}

#[test]
fn an_unknown_or_repeated_always_run_entry_fails_and_names_the_valid_workflows() {
    let unknown = err("alwaysRun { \"typo\" }");
    assert!(
        unknown.contains("options.alwaysRun names \"typo\""),
        "{unknown}"
    );
    assert!(unknown.contains("rust-ci"), "{unknown}");
    let repeated = err("alwaysRun { \"rust-ci\"; \"rust-ci\" }");
    assert!(
        repeated.contains("options.alwaysRun names a workflow more than once"),
        "{repeated}"
    );
}

#[test]
fn a_merged_recipe_unions_the_path_sets_and_without_narrows_the_union() {
    let all = ok("workflowLayout { [\"analysis\"] = \"merged\" }");
    let analysis = workflow(&all, "analysis");
    let condition = analysis["jobs"]["plumber"]["if"].as_str().unwrap();
    for category in ["code", "workflows", "skills"] {
        assert!(
            condition.contains(&format!("needs.changes.outputs.{category} == 'true'")),
            "{category}: {condition}"
        );
    }
    assert!(
        !condition.contains("needs.changes.outputs.rust"),
        "the union holds only the present tools' categories: {condition}"
    );
    // Every job of the merged workflow is gated on the same union, before its own condition.
    for job in ["zizmor", "agnix", "quality-gate", "plumber"] {
        let rendered = analysis["jobs"][job]["if"].as_str().unwrap();
        assert!(rendered.contains(condition), "{job}: {rendered}");
    }

    let narrowed = ok("workflowLayout { [\"analysis\"] = \"merged\" }; without { \"aislop\" }");
    let narrow = workflow(&narrowed, "analysis");
    assert!(narrow["jobs"].get("quality-gate").is_none());
    let condition = narrow["jobs"]["plumber"]["if"].as_str().unwrap();
    assert!(
        !condition.contains("needs.changes.outputs.code"),
        "leaving aislop out removes code from the union: {condition}"
    );
    assert!(condition.contains("needs.changes.outputs.workflows"));
    assert!(condition.contains("needs.changes.outputs.skills"));
}

#[test]
fn the_merged_testing_recipe_unions_the_three_checks_and_scaffold_check_keeps_its_pull_request_condition()
 {
    let all = ok("workflowLayout { [\"testing\"] = \"merged\" }");
    let testing = workflow(&all, "testing");
    let condition = testing["jobs"]["build-test"]["if"].as_str().unwrap();
    for category in ["code", "rust", "workflows", "deps"] {
        assert!(
            condition.contains(&format!("needs.changes.outputs.{category} == 'true'")),
            "{category}: {condition}"
        );
    }
    assert_eq!(
        testing["jobs"]["check"]["if"],
        format!("({condition}) && (github.event_name == 'pull_request')")
    );
    let narrowed =
        ok("workflowLayout { [\"testing\"] = \"merged\" }; without { \"scaffold-check\" }");
    let narrow = workflow(&narrowed, "testing");
    let condition = narrow["jobs"]["build-test"]["if"].as_str().unwrap();
    assert!(
        !condition.contains("needs.changes.outputs.code"),
        "leaving scaffold-check out removes code from the union: {condition}"
    );
}
