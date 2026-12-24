//! The `agent-policy` builtin (#506): the workflow that fails a pull request whose diff touches what the policy flags, its two scripts
//! and the seeded policy. Off by default. The scripts' own behaviour is covered by the bats tests beside the Builtin.

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = ".github/workflows/agent-policy.yml";
const POLICY: &str = ".scaffold/agent-policy.conf";
const SCRIPTS: [&str; 2] = ["agent-policy-gate.sh", "check-agent-policy.sh"];

fn try_render(ecosystem: &str, options: &str) -> Result<Value, String> {
    let toolchain = if ecosystem == "rust" {
        ""
    } else {
        "toolchain = null"
    };
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"{ecosystem}\"; {toolchain}; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("agent-policy.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn render(ecosystem: &str, options: &str) -> Value {
    try_render(ecosystem, options).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn file<'a>(contract: &'a Value, path: &str) -> Option<&'a Value> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
}

#[test]
fn a_consumer_that_does_not_opt_in_gets_nothing_new() {
    let contract = render(
        "rust",
        "toolchain = \"1.96.1\"; skills = false; binary = false",
    );
    for path in [WORKFLOW, POLICY] {
        assert!(file(&contract, path).is_none(), "{path} without the option");
    }
    assert!(
        !content(&contract, ".github/labels.txt").contains("agent-policy-approved"),
        "the label without the option"
    );
}

#[test]
fn opting_in_renders_the_workflow_the_scripts_the_label_and_a_policy_written_once() {
    let contract = render("typescript", "agentPolicy = true");
    assert!(
        file(&contract, WORKFLOW).is_some(),
        "the workflow is not rendered"
    );
    for script in SCRIPTS {
        let path = format!(".github/scripts/{script}");
        assert_eq!(mode(&contract, &path), "0755");
        assert_eq!(
            content(&contract, &path),
            read(&format!("pkl/Builtins/agent-policy/assets/{script}"))
        );
    }
    assert_eq!(file(&contract, POLICY).unwrap()["class"], "seed");
    assert!(content(&contract, ".github/labels.txt").contains("agent-policy-approved|"));
}

#[test]
fn the_seeded_policy_lists_the_dependency_files_of_its_ecosystem() {
    let typescript = render("typescript", "agentPolicy = true");
    let typescript = content(&typescript, POLICY);
    assert!(typescript.contains("\npath package.json\n"), "{typescript}");
    assert!(!typescript.contains("Cargo"), "{typescript}");
    let rust = render(
        "rust",
        "toolchain = \"1.96.1\"; skills = false; binary = false; agentPolicy = true",
    );
    let rust = content(&rust, POLICY);
    assert!(rust.contains("\npath Cargo.toml\n"), "{rust}");
    for path in [".github/*", ".scaffold/*", "AGENTS.md"] {
        assert!(rust.contains(&format!("\npath {path}\n")), "{path}: {rust}");
    }
}

#[test]
fn the_check_is_read_from_the_base_branch_and_runs_nothing_from_the_pull_request() {
    let contract = render("typescript", "agentPolicy = true");
    let workflow = parse_yaml(content(&contract, WORKFLOW)).expect("the workflow parses");
    assert!(
        workflow["on"].get("pull_request").is_none(),
        "a pull_request workflow is read from the pull request, which could then weaken it"
    );
    assert!(workflow["on"].get("pull_request_target").is_some());
    assert!(
        workflow.get("concurrency").is_none(),
        "a cancelled synchronize run would leave a stale approval label"
    );
    assert_eq!(
        workflow["permissions"],
        json!({ "contents": "read", "pull-requests": "write" })
    );
    let job = &workflow["jobs"]["agent-policy"];
    assert_eq!(job["name"], "Agent Policy", "the check context");
    let steps = job["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(
        steps[0]["with"]["ref"],
        "${{ github.event.pull_request.base.sha }}"
    );
    assert_eq!(steps[0]["with"]["persist-credentials"], false);
    assert_eq!(
        steps[1]["run"],
        "bash .github/scripts/agent-policy-gate.sh\n"
    );
}

#[test]
fn the_option_with_its_builtin_left_out_is_an_error() {
    let err = try_render(
        "typescript",
        "agentPolicy = true; without { \"agent-policy\" }",
    )
    .unwrap_err();
    assert!(
        err.contains("options.agentPolicy is true but options.without leaves out \"agent-policy\""),
        "{err}"
    );
}

#[test]
fn actionlint_passes_the_workflow() {
    let contract = render("typescript", "agentPolicy = true");
    let out = actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]);
    assert!(out.trim().is_empty(), "{out}");
}
