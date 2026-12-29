//! The `agent-policy` builtin (#506): the two workflows that hold a pull request whose diff touches what the policy flags, their two scripts
//! and the seeded policy. Off by default. The scripts' own behaviour is covered by the bats tests beside the Builtin.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("pr-agent-policy.yml");
const NOTICE: &str = workflow_path!("pr-checks-summary.yml");
const TRIGGER: &str = workflow_path!("pr-agent-policy-trigger.yml");
const COMMAND: &str = workflow_path!("pr-agent-policy-command.yml");
const APPROVE: &str = ".github/scripts/agent-policy-approve.sh";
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
    for path in [WORKFLOW, TRIGGER, POLICY] {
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
fn the_seeded_policy_flags_every_place_a_scaffold_config_may_live() {
    let contract = render("typescript", "agentPolicy = true");
    let policy = content(&contract, POLICY);
    for path in scaffold_core::layout::CONFIG_PATHS {
        assert!(
            scaffold_core::agent_policy::flags(policy, path),
            "{path}: {policy}"
        );
    }
}

#[test]
fn the_check_is_read_from_the_default_branch_and_runs_nothing_from_the_pull_request() {
    let contract = render("typescript", "agentPolicy = true");
    let workflow = parse_yaml(content(&contract, WORKFLOW)).expect("the workflow parses");
    for event in ["pull_request", "pull_request_target"] {
        assert!(workflow["on"].get(event).is_none(), "starts on {event}");
    }
    assert_eq!(
        workflow["on"]["workflow_run"],
        json!({ "workflows": ["PR: Agent policy trigger"], "types": ["requested"] })
    );
    assert!(
        workflow.get("concurrency").is_none(),
        "every requested run judges its head"
    );
    assert_eq!(workflow["permissions"], json!({}));
    let job = &workflow["jobs"]["agent-policy"];
    assert_eq!(
        job["permissions"],
        json!({ "actions": "read", "contents": "read", "pull-requests": "write", "statuses": "write" })
    );
    let steps = job["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert!(
        steps[0]["with"].get("ref").is_none(),
        "the default branch is checked out"
    );
    assert_eq!(steps[0]["with"]["persist-credentials"], false);
    assert_eq!(
        steps[1]["run"],
        "bash .github/scripts/agent-policy-gate.sh\n"
    );
}

#[test]
fn the_trigger_is_named_as_the_gate_follows_it_and_holds_no_token() {
    let contract = render("typescript", "agentPolicy = true");
    let trigger = parse_yaml(content(&contract, TRIGGER)).expect("the workflow parses");
    assert_eq!(trigger["name"], "PR: Agent policy trigger");
    assert_eq!(trigger["permissions"], json!({}));
    assert!(trigger["on"].get("pull_request").is_some());
    assert!(
        content(&contract, ".github/scripts/agent-policy-gate.sh")
            .contains("trigger=pr-agent-policy-trigger.yml")
    );
}

#[test]
fn the_checks_notice_follows_the_gate_and_reads_its_status() {
    let contract = render("typescript", "agentPolicy = true");
    let gate = parse_yaml(content(&contract, WORKFLOW)).expect("the workflow parses");
    assert_eq!(
        gate["run-name"],
        "Agent Policy for ${{ github.event.workflow_run.head_sha }}"
    );
    let notice = content(&contract, NOTICE);
    let notice = parse_yaml(notice).expect("the workflow parses");
    let follows = notice["on"]["workflow_run"]["workflows"]
        .as_array()
        .unwrap();
    assert!(follows.contains(&json!("PR: Agent policy")), "{follows:?}");
    let job = &notice["jobs"]["summary"];
    assert_eq!(job["permissions"]["statuses"], "read");
    assert!(
        job["if"]
            .as_str()
            .unwrap()
            .contains("github.event.workflow.name == 'PR: Agent policy'")
    );
}

#[test]
fn the_checks_notice_without_the_gate_asks_for_no_statuses() {
    let contract = render("typescript", "");
    let notice = content(&contract, NOTICE);
    assert!(!notice.contains("Agent Policy"), "{notice}");
    assert!(!notice.contains("statuses"), "{notice}");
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
    let out = actionlint(&[
        (WORKFLOW, content(&contract, WORKFLOW)),
        (TRIGGER, content(&contract, TRIGGER)),
        (NOTICE, content(&contract, NOTICE)),
    ]);
    assert!(out.trim().is_empty(), "{out}");
}

#[test]
fn the_approve_command_is_off_until_it_is_asked_for() {
    let contract = render("typescript", "agentPolicy = true");
    for path in [COMMAND, APPROVE] {
        assert!(file(&contract, path).is_none(), "{path} without the option");
    }
}

#[test]
fn the_approve_command_runs_the_default_branchs_script_with_the_apps_token() {
    let contract = render(
        "typescript",
        "agentPolicy = true; agentPolicyCommand = true",
    );
    assert_eq!(mode(&contract, APPROVE), "0755");
    assert_eq!(
        content(&contract, APPROVE),
        read("pkl/Builtins/agent-policy/assets/agent-policy-approve.sh")
    );
    let workflow = parse_yaml(content(&contract, COMMAND)).expect("the workflow parses");
    assert_eq!(
        workflow["on"],
        json!({ "issue_comment": { "types": ["created"] } })
    );
    assert_eq!(workflow["permissions"], json!({}));
    let job = &workflow["jobs"]["approve"];
    assert_eq!(
        job["permissions"],
        json!({ "actions": "read", "contents": "read", "pull-requests": "write" })
    );
    assert!(job["if"].as_str().unwrap().contains("'/approve'"));
    let steps = job["steps"].as_array().unwrap();
    assert!(steps[0]["with"].get("permission-contents").is_none());
    assert!(steps[1]["with"].get("ref").is_none(), "the default branch");
    assert_eq!(
        steps[2]["env"]["APP_SLUG"],
        "${{ github.event.comment.performed_via_github_app.slug }}"
    );
    let out = actionlint(&[(COMMAND, content(&contract, COMMAND))]);
    assert!(out.trim().is_empty(), "{out}");
}

#[test]
fn the_approve_command_without_the_gate_is_an_error() {
    let err = try_render("typescript", "agentPolicyCommand = true").unwrap_err();
    assert!(
        err.contains("options.agentPolicyCommand is true but options.agentPolicy is not"),
        "{err}"
    );
}
