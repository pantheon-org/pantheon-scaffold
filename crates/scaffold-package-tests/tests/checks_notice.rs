//! The one notice (#858): with `options.checksSummary` no tool posts a pull request comment of its own, or may write to pull requests
//! for one; a tool that passes with findings runs the step the notice looks for. Without it each tool comments as before.

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{content, eval, root, workflow_path};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const TOOLS: [(&str, &str); 5] = [
    ("agent-docs", "ctxharness"),
    ("agnix", "agnix"),
    ("plumber", "plumber"),
    ("secret-scan", "betterleaks"),
    ("scaffold-check", "check"),
];

fn render(options: &str) -> Value {
    let layout = "workflowLayout { [\"analysis\"] = \"separate\"; [\"testing\"] = \"separate\" }";
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} {layout} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let path = dir.path().join("notice.pkl");
    std::fs::write(&path, text).unwrap();
    eval(&path).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn job(contract: &Value, workflow: &str, job: &str) -> Value {
    let text = content(contract, &workflow_path(workflow));
    parse_yaml(text).expect("the workflow parses")["jobs"][job].clone()
}

fn names(job: &Value) -> Vec<&str> {
    let steps = job["steps"].as_array().expect("a job has steps");
    steps.iter().filter_map(|s| s["name"].as_str()).collect()
}

fn comments(job: &Value) -> bool {
    let steps = job["steps"].as_array().expect("a job has steps");
    steps.iter().any(|s| {
        s["uses"]
            .as_str()
            .is_some_and(|u| u.contains("create-or-update-comment"))
    })
}

#[test]
fn with_the_notice_no_tool_comments_or_may_write_to_pull_requests() {
    let contract = render("");
    for (workflow, id) in TOOLS {
        let job = job(&contract, workflow, id);
        assert!(!comments(&job), "{workflow}");
        assert_ne!(job["permissions"]["pull-requests"], "write", "{workflow}");
    }
}

#[test]
fn a_tool_that_passes_with_findings_runs_the_step_the_notice_looks_for() {
    let contract = render("");
    for (workflow, id) in [
        ("agent-docs", "ctxharness"),
        ("plumber", "plumber"),
        ("scaffold-check", "check"),
    ] {
        let job = job(&contract, workflow, id);
        assert!(names(&job).contains(&"Needs a look"), "{workflow}");
    }
}

#[test]
fn a_scaffold_check_that_passes_with_warnings_is_posted_without_the_notice_too() {
    let job = job(&render("checksSummary = false;"), "scaffold-check", "check");
    let step = |name: &str| {
        let steps = job["steps"].as_array().unwrap();
        steps.iter().find(|s| s["name"] == name).unwrap().clone()
    };
    assert_eq!(
        step("Assemble the scaffold check comment")["id"],
        "assemble"
    );
    let posted = step("Post or update the scaffold check comment")["if"].clone();
    assert!(
        posted
            .as_str()
            .unwrap()
            .contains("|| steps.assemble.outputs.warnings == 'true' ||"),
        "{posted}"
    );
}

#[test]
fn without_the_notice_each_tool_posts_its_own_comment() {
    let contract = render("checksSummary = false;");
    for (workflow, id) in TOOLS {
        // ctxharness writes from a job of its own (#964).
        let id = if id == "ctxharness" {
            "ctxharness-report"
        } else {
            id
        };
        let job = job(&contract, workflow, id);
        assert!(comments(&job), "{workflow}");
        assert_eq!(job["permissions"]["pull-requests"], "write", "{workflow}");
    }
}
