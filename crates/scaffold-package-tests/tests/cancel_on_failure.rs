//! options.cancelOnFailure (issue #413): a workflow whose jobs run side by side cancels the rest of its run as soon as one job fails. Each such
//! job gets a watcher job, `<job>-cancel-run`, that needs it, runs only on `failure()` and calls `gh run cancel`. Only the watcher holds
//! `actions: write`, so no job that builds or tests code is given a token that can manage runs (ADR-0037).

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use scaffold_package_tests::workflow::{Workflow, needs};
use serde_json::{Value, json};

fn render_with(options: &str, extra: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         import \"file://{root}/pkl/Workflows.pkl\"\n\
         options {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options)\n{extra} }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("cancel.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn render(options: &str) -> Value {
    render_with(options, "")
}

fn workflow(contract: &Value, name: &str) -> Value {
    parse_yaml(content(contract, &format!(".github/workflows/{name}.yml")))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn job_ids(doc: &Value) -> Vec<String> {
    doc["jobs"].as_object().unwrap().keys().cloned().collect()
}

fn watchers(doc: &Value) -> Vec<String> {
    job_ids(doc)
        .into_iter()
        .filter(|k| k.ends_with("-cancel-run"))
        .collect()
}

/// Two jobs with no order between them, a chain of two, and a job that waits for one of a pair.
const CUSTOM: &str = r#"
["pair"] = new Workflows.Workflow {
  name = "pair"; on { ["workflow_dispatch"] = new Mapping {} }
  jobs { ["a"] { steps { new { run = "true" } } }; ["b"] { steps { new { run = "true" } } } }
}
["chain"] = new Workflows.Workflow {
  name = "chain"; on { ["workflow_dispatch"] = new Mapping {} }
  jobs { ["a"] { steps { new { run = "true" } } }; ["b"] { needs { "a" }; steps { new { run = "true" } } } }
}
["fan"] = new Workflows.Workflow {
  name = "fan"; on { ["workflow_dispatch"] = new Mapping {} }
  jobs {
    ["a"] { steps { new { run = "true" } } }
    ["b"] { steps { new { run = "true" } } }
    ["c"] { needs { "a" }; steps { new { run = "true" } } }
    ["d"] { needs { "c" }; steps { new { run = "true" } } }
  }
}
["opted-out"] = new Workflows.Workflow {
  name = "opted-out"; on { ["workflow_dispatch"] = new Mapping {} }; cancelOnFailure = false
  jobs { ["a"] { steps { new { run = "true" } } }; ["b"] { steps { new { run = "true" } } } }
}
"#;

#[test]
fn each_job_of_a_workflow_with_parallel_jobs_gets_a_watcher_that_cancels_the_run_when_it_fails() {
    let doc = workflow(&render_with("", CUSTOM), "pair");
    assert_eq!(watchers(&doc), vec!["a-cancel-run", "b-cancel-run"]);
    let watcher = &doc["jobs"]["a-cancel-run"];
    assert_eq!(
        watcher,
        &json!({
            "name": "Cancel the run (a failed)",
            "runs-on": "ubuntu-latest",
            "needs": ["a"],
            "if": "failure()",
            "permissions": { "actions": "write" },
            "timeout-minutes": 5,
            "steps": [{
                "name": "Cancel the other jobs of this run",
                "run": "gh run cancel \"$GITHUB_RUN_ID\" --repo \"$GITHUB_REPOSITORY\" \\\n  || echo \"::warning title=Run not cancelled::the token cannot cancel this run (a fork's pull request has a read-only token), so the other jobs run to the end\"\n",
                "env": { "GH_TOKEN": "${{ github.token }}" }
            }]
        })
    );
}

#[test]
fn the_watchers_leave_the_jobs_they_watch_unchanged() {
    let options = "miseTasks { new { name = \"lint\" }; new { name = \"test\" } }";
    let on = workflow(&render(options), "mise-ci");
    let off = workflow(
        &render(&format!("{options}; cancelOnFailure = false")),
        "mise-ci",
    );
    assert_eq!(watchers(&on), vec!["lint-cancel-run", "test-cancel-run"]);
    for job in job_ids(&off) {
        assert_eq!(on["jobs"][&job], off["jobs"][&job], "{job}");
    }
    assert_eq!(on["permissions"], off["permissions"]);
}

/// betterleaks and kingfisher are two reports, and kingfisher's live check matters most when betterleaks has found something.
#[test]
fn the_secret_scan_jobs_do_not_cancel_each_other() {
    assert!(watchers(&workflow(&render(""), "secret-scan")).is_empty());
}

#[test]
fn a_workflow_of_one_job_gets_no_watcher() {
    let contract = render("");
    for name in ["commit-types", "cargo-deny", "no-cache-files"] {
        assert!(watchers(&workflow(&contract, name)).is_empty(), "{name}");
    }
}

#[test]
fn a_job_gets_a_watcher_only_when_another_job_can_still_be_running_after_it_fails() {
    let contract = render_with("", CUSTOM);
    assert_eq!(
        watchers(&workflow(&contract, "pair")),
        vec!["a-cancel-run", "b-cancel-run"]
    );
    // b only starts once a has passed, and is skipped when a fails: there is nothing left to cancel.
    assert!(watchers(&workflow(&contract, "chain")).is_empty());
    // b runs beside a, c and d, so each of them has something to cancel.
    assert_eq!(
        watchers(&workflow(&contract, "fan")),
        vec![
            "a-cancel-run",
            "b-cancel-run",
            "c-cancel-run",
            "d-cancel-run"
        ]
    );
}

#[test]
fn a_workflow_or_the_whole_configuration_can_switch_the_watchers_off() {
    let contract = render_with("", CUSTOM);
    assert!(watchers(&workflow(&contract, "opted-out")).is_empty());
    let off = render_with("cancelOnFailure = false", CUSTOM);
    for name in ["pair", "fan"] {
        assert!(watchers(&workflow(&off, name)).is_empty(), "{name}");
    }
}

#[test]
fn every_job_of_the_merged_analysis_workflow_gets_a_watcher() {
    let doc = workflow(
        &render("workflowLayout { [\"analysis\"] = \"merged\" }"),
        "analysis",
    );
    let jobs: Vec<String> = job_ids(&doc)
        .into_iter()
        .filter(|k| k != "changes" && k != "ctxharness" && !k.ends_with("-cancel-run"))
        .collect();
    assert!(jobs.len() > 1);
    let expected: Vec<String> = jobs.iter().map(|j| format!("{j}-cancel-run")).collect();
    assert_eq!(watchers(&doc), expected);
}

#[test]
fn a_job_already_named_like_a_watcher_is_refused() {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Workflows.pkl\"\n\
         workflows {{ [\"clash\"] = new Workflows.Workflow {{ name = \"clash\"; on {{ [\"workflow_dispatch\"] = new Mapping {{}} }}\n\
         jobs {{ [\"a\"] {{ steps {{ new {{ run = \"true\" }} }} }}; [\"a-cancel-run\"] {{ steps {{ new {{ run = \"true\" }} }} }} }} }} }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("clash.pkl");
    std::fs::write(&config, text).unwrap();
    let error = eval(&config).expect_err("the job id is taken");
    assert!(error.contains("a-cancel-run"), "{error}");
}

#[test]
fn the_rendered_watchers_pass_actionlint() {
    let contract = render_with("workflowLayout { [\"analysis\"] = \"merged\" }", CUSTOM);
    let files: Vec<(String, String)> = ["analysis", "pair", "fan"]
        .iter()
        .map(|n| {
            (
                format!(".github/workflows/{n}.yml"),
                content(&contract, &format!(".github/workflows/{n}.yml")).to_owned(),
            )
        })
        .collect();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let out = actionlint(&refs);
    assert!(out.is_empty(), "{out}");
}

/// ci.yml is hand-written, so it carries its watchers by hand, in the shape the package renders.
#[test]
fn every_job_of_the_hand_written_ci_workflow_has_a_watcher() {
    let ci = Workflow::load(".github/workflows/ci.yml");
    let pair = workflow(&render_with("", CUSTOM), "pair");
    let shape = &pair["jobs"]["a-cancel-run"];
    for (id, job) in ci.jobs() {
        if id.ends_with("-cancel-run") {
            let watched = id.trim_end_matches("-cancel-run");
            assert!(!ci.job(watched).is_null(), "{id} watches no job");
            assert_eq!(needs(job), vec![watched.to_owned()], "{id}");
            for key in ["if", "permissions", "runs-on", "timeout-minutes", "steps"] {
                assert_eq!(job[key], shape[key], "{id}: {key}");
            }
            continue;
        }
        assert!(
            !ci.doc["jobs"][format!("{id}-cancel-run")].is_null(),
            "ci.yml job {id} has no watcher"
        );
    }
}

/// A matrix leg that fails cancels its siblings, so the watcher of the matrix job does not wait for them to finish.
#[test]
fn the_matrix_jobs_of_ci_fail_fast() {
    let ci = Workflow::load(".github/workflows/ci.yml");
    for (id, job) in ci.jobs() {
        if job["strategy"].is_object() {
            assert_ne!(job["strategy"]["fail-fast"], json!(false), "{id}");
        }
    }
}
