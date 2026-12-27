//! options.workflowLayout["analysis"] = "merged": zizmor, agnix, aislop and plumber as the jobs of one workflow, `analysis.yml`. features/analysis.feature
//! shows the behaviour through the runner. These tests compare the merged jobs with the four separate workflows, so a merge cannot change a step, a
//! job name (the required status checks) or a permission without a test failing.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, jobs, root, workflow_path};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};
use std::process::Command;

const TOOLS: [&str; 5] = ["zizmor", "agnix", "aislop", "plumber", "ctxharness"];

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("analysis.pkl");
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
    let config = dir.path().join("analysis.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).expect_err("the options are not valid")
}

fn separate(extra: &str) -> Value {
    render(&format!(
        "workflowLayout {{ [\"analysis\"] = \"separate\" }}; {extra}"
    ))
}

fn merged(extra: &str) -> Value {
    render(&format!(
        "workflowLayout {{ [\"analysis\"] = \"merged\" }}; {extra}"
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

/// The separate workflow a tool has in the `separate` layout.
fn file_of(tool: &str) -> &str {
    if tool == "ctxharness" {
        "agent-docs"
    } else {
        tool
    }
}

/// The id of the job a tool has in the merged workflow. aislop's job is `quality-gate` in both layouts.
fn job_id(tool: &str) -> &str {
    if tool == "aislop" {
        "quality-gate"
    } else {
        tool
    }
}

#[test]
fn the_default_renders_analysis_yml_and_none_of_the_separate_workflows() {
    let contract = render("");
    for name in TOOLS {
        assert!(!has_file(&contract, &workflow_path(name)), "{name}");
    }
    // An empty layout and a layout that says `merged` are the same render.
    let path = workflow_path!("scan-analysis.yml");
    assert_eq!(content(&contract, path), content(&merged(""), path));
}

#[test]
fn a_separate_layout_renders_one_workflow_for_each_of_them() {
    let contract = separate("");
    for name in TOOLS {
        let file = if name == "ctxharness" {
            "agent-docs"
        } else {
            name
        };
        assert!(has_file(&contract, &workflow_path(file)), "{name}");
    }
    assert!(!has_file(&contract, workflow_path!("scan-analysis.yml")));
}

#[test]
fn the_merged_jobs_keep_the_ids_names_and_steps_of_the_separate_workflows() {
    let apart = separate("");
    let both = merged("");
    let analysis = workflow(&both, "analysis");
    for tool in TOOLS {
        let alone = workflow(&apart, file_of(tool));
        let id = job_id(tool);
        let before = &alone["jobs"][id];
        let after = &analysis["jobs"][id];
        for key in ["name", "runs-on", "timeout-minutes", "steps"] {
            assert_eq!(after[key], before[key], "{tool}: {key}");
        }
    }
    // The `-cancel-run` watchers (options.cancelOnFailure, tests/cancel_on_failure.rs) are not merged jobs.
    assert_eq!(own_jobs(&analysis).len(), 6);
    for key in ["name", "needs", "steps"] {
        assert_eq!(
            analysis["jobs"]["ctxharness-report"][key],
            workflow(&apart, "agent-docs")["jobs"]["ctxharness-report"][key],
            "{key}"
        );
    }
}

#[test]
fn the_merged_job_names_are_the_names_of_the_required_status_checks() {
    let names: Vec<(String, Option<String>)> =
        jobs(content(&merged(""), workflow_path!("scan-analysis.yml")))
            .into_iter()
            .filter(|(id, _)| id != "changes" && !id.ends_with("-cancel-run"))
            .collect();
    let expected = [
        ("zizmor", "zizmor"),
        ("agnix", "agnix"),
        ("quality-gate", "aislop quality gate"),
        ("plumber", "Plumber Score"),
        ("ctxharness", "ctxharness"),
        ("ctxharness-report", "ctxharness report"),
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
fn the_workflow_holds_only_read_and_each_job_holds_the_scopes_its_tool_had() {
    let apart = separate("");
    let analysis = workflow(&merged(""), "analysis");
    assert_eq!(analysis["permissions"], json!({ "contents": "read" }));
    assert!(analysis.get("env").is_none(), "no workflow-level env");
    // agnix and plumber carry their write scopes on their jobs; the other two read.
    assert_eq!(
        analysis["jobs"]["agnix"]["permissions"],
        workflow(&apart, "agnix")["jobs"]["agnix"]["permissions"]
    );
    assert_eq!(
        analysis["jobs"]["plumber"]["permissions"],
        workflow(&apart, "plumber")["jobs"]["plumber"]["permissions"]
    );
    for id in ["zizmor", "quality-gate"] {
        assert_eq!(
            analysis["jobs"][id]["permissions"],
            json!({ "contents": "read" }),
            "{id}"
        );
    }
    // agnix read AGNIX_VERSION and AGNIX_SHA256 from the workflow; the job carries them now.
    assert_eq!(
        analysis["jobs"]["agnix"]["env"],
        workflow(&apart, "agnix")["env"]
    );
}

#[test]
fn the_schedule_runs_plumber_alone_and_agnix_keeps_its_fork_guard_in_brackets() {
    let analysis = workflow(&merged(""), "analysis");
    assert_eq!(
        analysis["on"]["schedule"],
        json!([{ "cron": "41 3 * * 1" }])
    );
    let union = "needs.changes.outputs.code == 'true' || needs.changes.outputs.workflows == 'true' || needs.changes.outputs.skills == 'true'";
    let guard = "github.event_name != 'schedule'";
    assert_eq!(
        analysis["jobs"]["zizmor"]["if"],
        format!("({union}) && ({guard})")
    );
    assert_eq!(
        analysis["jobs"]["quality-gate"]["if"],
        format!("({union}) && ({guard})")
    );
    assert_eq!(
        analysis["jobs"]["agnix"]["if"],
        format!(
            "({union}) && (({guard}) && (github.event_name == 'push' || github.event.pull_request.head.repo.fork == false))"
        )
    );
    assert_eq!(analysis["jobs"]["plumber"]["if"], union);
}

#[test]
fn without_plumber_there_is_no_schedule_and_no_guard() {
    let analysis = workflow(&merged("without { \"plumber\" }"), "analysis");
    assert!(analysis["on"].get("schedule").is_none());
    let union = "needs.changes.outputs.code == 'true' || needs.changes.outputs.workflows == 'true' || needs.changes.outputs.skills == 'true'";
    assert_eq!(analysis["jobs"]["zizmor"]["if"], union);
    assert_eq!(analysis["jobs"]["quality-gate"]["if"], union);
    assert_eq!(
        analysis["jobs"]["agnix"]["if"],
        format!(
            "({union}) && (github.event_name == 'push' || github.event.pull_request.head.repo.fork == false)"
        )
    );
    assert!(analysis["jobs"].get("plumber").is_none());
}

#[test]
fn leaving_every_tool_out_renders_no_analysis_workflow_and_no_separate_one() {
    let contract =
        merged("without { \"zizmor\"; \"agnix\"; \"aislop\"; \"plumber\"; \"ctxharness\" }");
    for name in [
        "analysis",
        "zizmor",
        "agnix",
        "aislop",
        "plumber",
        "agent-docs",
    ] {
        assert!(!has_file(&contract, &workflow_path(name)), "{name}");
    }
}

#[test]
fn the_merged_workflow_passes_actionlint() {
    let contract = merged("");
    let text = content(&contract, workflow_path!("scan-analysis.yml"));
    assert_eq!(
        actionlint(&[(workflow_path!("scan-analysis.yml"), text)]),
        ""
    );
}

#[test]
fn dependabot_counts_the_tools_left_out_of_a_merged_workflow() {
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
    // zizmor is left out: its workflow is the repository's own, outside the exclude list.
    let kept = entry(&merged("without { \"zizmor\" }")).expect("the github-actions entry");
    let excluded = kept["exclude-paths"].as_array().unwrap();
    assert!(excluded.contains(&json!(workflow_path!("scan-analysis.yml"))));
    assert!(!excluded.contains(&json!(workflow_path!("scan-zizmor.yml"))));
}

#[test]
fn a_layout_key_that_is_not_a_recipe_names_it_and_lists_the_recipes() {
    let error = error_of("workflowLayout { [\"analyses\"] = \"merged\" }");
    assert!(
        error.contains("\"analyses\", which is not a workflow recipe of this package version"),
        "{error}"
    );
    assert!(error.contains("Recipes: analysis"), "{error}");
}

#[test]
fn a_layout_value_that_is_not_a_layout_is_refused() {
    let error = error_of("workflowLayout { [\"analysis\"] = \"both\" }");
    assert!(
        error.contains("separate") && error.contains("merged"),
        "{error}"
    );
}

/// The contract of a merged repository whose workflows are `workflows_expr`, an expression over `Builtins.standardWorkflows(options)` and `Presets`.
fn merged_with_preset(workflows_expr: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\nimport \"file://{root}/pkl/Presets.pkl\"\n\
         options {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false; workflowLayout {{ [\"analysis\"] = \"merged\" }} }}\n\
         workflows = {workflows_expr}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("preset.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

#[test]
fn a_preset_amends_a_job_of_the_merged_workflow() {
    let contract = merged_with_preset(
        "Presets.amendWorkflow(Builtins.standardWorkflows(options), \"analysis\", (w) -> w.amendJob(\"zizmor\", (j) -> (j) { `timeout-minutes` = 33 }))",
    )
    .unwrap();
    let analysis = workflow(&contract, "analysis");
    assert_eq!(analysis["jobs"]["zizmor"]["timeout-minutes"], 33);
    assert_eq!(analysis["jobs"]["agnix"]["timeout-minutes"], 10);
}

#[test]
fn compose_fails_naming_both_sources_on_a_duplicate_job_id() {
    let dir = temp_dir();
    let module = dir.path().join("compose.pkl");
    std::fs::write(
        &module,
        format!(
            "import \"file://{root}/pkl/Builtins/Shared.pkl\"\nimport \"file://{root}/pkl/Jobs.pkl\"\n\
             local jobs = new Mapping<String, Jobs.Job> {{ [\"build\"] = new Jobs.Job {{ steps = new Listing {{}} }} }}\n\
             merged = Shared.compose(List(Pair(\"zizmor\", jobs), Pair(\"agnix\", jobs)))\n",
            root = root().to_string_lossy()
        ),
    )
    .unwrap();
    let output = Command::new("pkl")
        .args(["eval", "--format", "json"])
        .arg(&module)
        .output()
        .expect("pkl runs");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("job \"build\" is in more than one part: zizmor and agnix"),
        "{stderr}"
    );
}

#[test]
fn ctxharness_runs_on_every_change_and_its_failure_cancels_nothing() {
    let analysis = workflow(&merged(""), "analysis");
    let job = &analysis["jobs"]["ctxharness"];
    assert_eq!(job["if"], "github.event_name != 'schedule'");
    assert!(job.get("needs").is_none(), "{job}");
    assert!(analysis["jobs"].get("ctxharness-cancel-run").is_none());
    assert!(analysis["jobs"].get("zizmor-cancel-run").is_some());
}

#[test]
fn ctxharness_alone_renders_an_analysis_workflow_without_a_classifier() {
    let contract = merged("without { \"zizmor\"; \"agnix\"; \"aislop\"; \"plumber\" }");
    let analysis = workflow(&contract, "analysis");
    assert!(analysis["jobs"].get("changes").is_none());
    assert!(analysis["jobs"]["ctxharness"].get("if").is_none());
}

#[test]
fn always_run_naming_a_moved_workflow_ungates_the_merged_one() {
    let analysis = workflow(&merged("alwaysRun { \"zizmor\" }"), "analysis");
    assert!(analysis["jobs"].get("changes").is_none());
}

#[test]
fn a_preset_that_names_a_moved_workflow_is_told_the_merged_workflow_and_job() {
    for (old, job) in [
        ("zizmor", "zizmor"),
        ("aislop", "quality-gate"),
        ("agent-docs", "ctxharness"),
    ] {
        let error = merged_with_preset(&format!(
            "Presets.amendWorkflow(Builtins.standardWorkflows(options), \"{old}\", (w) -> w)"
        ))
        .expect_err("a moved workflow");
        assert!(
            error.contains(&format!(
                "is now the job \"{job}\" of the workflow \"analysis\""
            )),
            "{old}: {error}"
        );
    }
}
