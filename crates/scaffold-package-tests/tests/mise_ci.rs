//! The mise-ci builtin: one job per mise task, named after the task, for a repository whose gates are mise tasks.
//! pkl/Builtins/mise-ci/tests/mise-ci.feature
//! shows the behaviour through the runner. These tests fix the shape of the workflow and the option checks, so a task, token or base-ref path
//! cannot move without a test failing.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, expect_pins, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

/// The tasks the tests render: two ordinary ones, one with the token, and one for pull requests only.
const TASKS: &str = r#"miseTasks {
  new { name = "lint" }
  new { name = "test"; token = true }
  new { name = "mutation"; pullRequest = true }
}
miseInstallTask = "install""#;

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("mise-ci.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn error_of(options: &str) -> String {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("mise-ci.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).expect_err("the options are not valid")
}

fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, workflow_path!("ci-mise.yml"))).expect("the workflow parses")
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

/// The `mise` version in Tools.pkl, so a test does not repeat the pin.
fn mise_version() -> String {
    let text = read("pkl/Tools.pkl");
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("const mise: String ="))
        .expect("Tools.pkl pins mise");
    line.split('"').nth(1).expect("a quoted version").to_owned()
}

fn step<'a>(job: &'a Value, name: &str) -> &'a Value {
    job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("a step named {name}"))
}

#[test]
fn no_mise_task_renders_no_workflow() {
    let contract = render("");
    assert!(!has_file(&contract, workflow_path!("ci-mise.yml")));
}

#[test]
fn one_job_per_task_is_named_after_the_task_in_the_listed_order() {
    let workflow = workflow(&render(TASKS));
    // Each task runs beside the others, so each has a `-cancel-run` watcher (options.cancelOnFailure, tests/cancel_on_failure.rs).
    let ids: Vec<&String> = workflow["jobs"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| !k.ends_with("-cancel-run"))
        .collect();
    assert_eq!(ids, ["lint", "test", "mutation"]);
    for id in ids {
        assert_eq!(workflow["jobs"][id]["name"], json!(id));
    }
}

#[test]
fn every_job_trusts_the_repository_for_mise_and_holds_read_only_permissions() {
    let contract = render(TASKS);
    let workflow = workflow(&contract);
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    for id in ["lint", "test", "mutation"] {
        assert_eq!(
            workflow["jobs"][id]["env"]["MISE_TRUSTED_CONFIG_PATHS"],
            json!("${{ github.workspace }}"),
            "{id}"
        );
    }
}

#[test]
fn the_mise_version_comes_from_tools_pkl_and_its_downloads_get_the_job_token() {
    let workflow = workflow(&render(TASKS));
    let mise = workflow["jobs"]["lint"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| {
            s["uses"]
                .as_str()
                .unwrap_or("")
                .starts_with("jdx/mise-action@")
        })
        .expect("the mise-action step");
    assert_eq!(mise["with"]["version"], json!(mise_version()));
    assert_eq!(
        mise["env"]["GITHUB_TOKEN"],
        json!("${{ secrets.GITHUB_TOKEN }}")
    );
}

#[test]
fn the_install_task_runs_before_each_task_and_is_left_out_when_unset() {
    let with_install = workflow(&render(TASKS));
    let expected = [
        ("lint", "Run lint"),
        ("test", "Run test"),
        ("mutation", "Run mutation against the base branch"),
    ];
    for (id, task_step) in expected {
        let names: Vec<&str> = with_install["jobs"][id]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["name"].as_str())
            .collect();
        assert_eq!(names, ["Install dependencies", task_step], "{id}");
        assert_eq!(
            step(&with_install["jobs"][id], "Install dependencies")["env"]["INSTALL_TASK"],
            json!("install")
        );
    }
    let without = workflow(&render(r#"miseTasks { new { name = "lint" } }"#));
    let names: Vec<&str> = without["jobs"]["lint"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["name"].as_str())
        .collect();
    assert_eq!(names, ["Run lint"], "no install step");
}

#[test]
fn the_token_reaches_only_the_tasks_that_ask_for_it() {
    let workflow = workflow(&render(TASKS));
    assert!(
        step(&workflow["jobs"]["lint"], "Run lint")["env"]
            .get("GH_TOKEN")
            .is_none()
    );
    assert_eq!(
        step(&workflow["jobs"]["test"], "Run test")
            .get("env")
            .unwrap()["GH_TOKEN"],
        json!("${{ github.token }}")
    );
    assert!(
        step(
            &workflow["jobs"]["mutation"],
            "Run mutation against the base branch"
        )["env"]
            .get("GH_TOKEN")
            .is_none()
    );
}

#[test]
fn a_pull_request_task_runs_on_pull_requests_only_against_the_base_branch_with_the_whole_history() {
    let workflow = workflow(&render(TASKS));
    let mutation = &workflow["jobs"]["mutation"];
    assert_eq!(mutation["if"], json!("github.event_name == 'pull_request'"));
    assert_eq!(mutation["steps"][0]["with"]["fetch-depth"], json!(0));
    assert_eq!(
        mutation["steps"][3]["run"],
        json!("mise run \"$TASK\" \"origin/$BASE_REF\"")
    );
    assert_eq!(
        mutation["steps"][3]["env"]["BASE_REF"],
        json!("${{ github.base_ref }}")
    );
    for id in ["lint", "test"] {
        assert!(workflow["jobs"][id].get("if").is_none(), "{id}");
        assert_eq!(
            workflow["jobs"][id]["steps"][0]["with"]["fetch-depth"],
            json!(1),
            "{id}"
        );
    }
}

#[test]
fn the_fetch_depth_option_reaches_every_task_that_is_not_a_pull_request_task() {
    let workflow = workflow(&render(&format!("{TASKS}\nmiseFetchDepth = 0")));
    for id in ["lint", "test", "mutation"] {
        assert_eq!(
            workflow["jobs"][id]["steps"][0]["with"]["fetch-depth"],
            json!(0),
            "{id}"
        );
    }
}

#[test]
fn the_builtin_sits_beside_rust_ci_rather_than_replacing_it() {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false; {TASKS} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("mise-ci-rust.pkl");
    std::fs::write(&config, text).unwrap();
    let contract = eval(&config).unwrap();
    assert!(has_file(&contract, workflow_path!("ci-testing.yml")));
    assert!(has_file(&contract, workflow_path!("ci-mise.yml")));
}

#[test]
fn leaving_mise_ci_out_with_no_tasks_changes_nothing() {
    let plain = render("");
    let left_out = render("without { \"mise-ci\" }");
    assert_eq!(plain, left_out);
}

#[test]
fn dependabot_excludes_the_mise_ci_workflow_it_renders() {
    // Leaving zizmor out gives the github-actions entry something to scan, so Dependabot renders the list.
    let contract = render(&format!("{TASKS}\nwithout {{ \"zizmor\" }}"));
    let doc = parse_yaml(content(&contract, ".github/dependabot.yml")).unwrap();
    let entry = doc["updates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["package-ecosystem"] == "github-actions")
        .expect("the github-actions entry");
    assert!(
        entry["exclude-paths"]
            .as_array()
            .unwrap()
            .contains(&json!(workflow_path!("ci-mise.yml")))
    );
}

#[test]
fn the_builtin_uses_only_the_checkout_and_mise_pins_and_no_escape_hatch() {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {TASKS} }}\n\
         workflows {{ [\"mise-ci\"] = Builtins.miseCi(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("mise-ci-only.pkl");
    std::fs::write(&config, text).unwrap();
    let contract = eval(&config).unwrap();
    expect_pins(&contract["pins"], &["actions/checkout", "jdx/mise-action"]);
    assert_eq!(contract["escapeHatch"]["uses"], 0);
}

#[test]
fn the_rendered_workflow_passes_actionlint() {
    let contract = render(TASKS);
    let text = content(&contract, workflow_path!("ci-mise.yml"));
    assert_eq!(actionlint(&[(workflow_path!("ci-mise.yml"), text)]), "");
}

#[test]
fn a_task_name_that_is_not_a_job_id_is_refused() {
    let error = error_of(r#"miseTasks { new { name = "test:unit" } }"#);
    assert!(
        error.contains("options.miseTasks has the task name \"test:unit\""),
        "{error}"
    );
    assert!(error.contains("GitHub job id"), "{error}");
}

#[test]
fn a_task_listed_twice_is_refused() {
    let error = error_of(r#"miseTasks { new { name = "lint" }; new { name = "lint" } }"#);
    assert!(
        error.contains("options.miseTasks lists a task more than once: lint"),
        "{error}"
    );
}

#[test]
fn an_install_task_that_is_not_a_mise_task_name_is_refused() {
    let error = error_of(r#"miseTasks { new { name = "lint" } }; miseInstallTask = "npm install""#);
    assert!(
        error.contains("options.miseInstallTask is \"npm install\""),
        "{error}"
    );
}

#[test]
fn a_negative_fetch_depth_is_refused() {
    let error = error_of(r#"miseTasks { new { name = "lint" } }; miseFetchDepth = -1"#);
    assert!(error.contains("options.miseFetchDepth is -1"), "{error}");
    assert!(error.contains("0 (the whole history)"), "{error}");
}

#[test]
fn tasks_configured_while_mise_ci_is_left_out_are_refused() {
    let error = error_of(&format!("{TASKS}\nwithout {{ \"mise-ci\" }}"));
    assert!(
        error.contains("options.miseTasks is set but options.without leaves out \"mise-ci\""),
        "{error}"
    );
}

#[test]
fn calling_the_builtin_with_no_tasks_fails_with_a_clear_message() {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\" }}\n\
         workflows {{ [\"mise-ci\"] = Builtins.miseCi(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("mise-ci-empty.pkl");
    std::fs::write(&config, text).unwrap();
    let error = eval(&config).expect_err("a workflow with no jobs is refused");
    assert!(error.contains("options.miseTasks is empty"), "{error}");
    assert!(error.contains("list at least one task"), "{error}");
}
