//! The pages builtin: a static site built with a mise task and deployed to GitHub Pages. pkl/Builtins/pages/tests/pages.feature shows
//! the behaviour through
//! the runner. These tests fix the shape of the workflow and the option checks, so a task, artifact path, deploy mode or job id cannot move
//! without a test failing.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, expect_pins, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

/// The site the tests render: an install task, the build task and the folder it writes.
const PAGES: &str =
    r#"pages = new { buildTask = "build"; installTask = "install"; artifactPath = "public" }"#;

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("pages.pkl");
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
    let config = dir.path().join("pages.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).expect_err("the options are not valid")
}

fn workflow(contract: &Value) -> Value {
    parse_yaml(content(contract, workflow_path!("repo-pages.yml"))).expect("the workflow parses")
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
fn no_pages_option_renders_no_workflow() {
    let contract = render("");
    assert!(!has_file(&contract, workflow_path!("repo-pages.yml")));
}

#[test]
fn the_build_runs_on_pull_requests_pushes_to_main_and_by_hand() {
    let workflow = workflow(&render(PAGES));
    let mut keys: Vec<&str> = workflow["on"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["pull_request", "push", "workflow_dispatch"]);
    assert_eq!(workflow["on"]["push"], json!({ "branches": ["main"] }));
    assert_eq!(workflow["on"]["pull_request"], json!({}));
}

#[test]
fn the_build_installs_then_builds_with_the_mise_version_from_tools_pkl() {
    let workflow = workflow(&render(PAGES));
    let build = &workflow["jobs"]["build"];
    let names: Vec<&str> = build["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["name"].as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Install dependencies",
            "Build the site",
            "Configure GitHub Pages",
            "Upload the site"
        ]
    );
    assert_eq!(
        step(build, "Install dependencies")["env"]["INSTALL_TASK"],
        json!("install")
    );
    assert_eq!(
        step(build, "Build the site")["env"]["BUILD_TASK"],
        json!("build")
    );
    let mise = build["steps"]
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
fn the_install_step_is_left_out_when_unset() {
    let workflow = workflow(&render(
        r#"pages = new { buildTask = "site"; artifactPath = "dist" }"#,
    ));
    let names: Vec<&str> = workflow["jobs"]["build"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["name"].as_str())
        .collect();
    assert!(!names.contains(&"Install dependencies"), "{names:?}");
    assert_eq!(
        step(&workflow["jobs"]["build"], "Build the site")["env"]["BUILD_TASK"],
        json!("site")
    );
}

#[test]
fn the_build_waits_for_the_jobs_the_option_lists() {
    let with_needs = workflow(&render(
        r#"pages = new { buildTask = "build"; needs { "gate"; "docs" } }"#,
    ));
    assert_eq!(
        with_needs["jobs"]["build"]["needs"],
        json!(["gate", "docs"])
    );
    let no_needs = workflow(&render(PAGES));
    assert!(no_needs["jobs"]["build"].get("needs").is_none());
}

#[test]
fn the_upload_path_is_the_artifact_path_and_the_checkout_takes_the_whole_history() {
    let workflow = workflow(&render(
        r#"pages = new { buildTask = "build"; artifactPath = "dist" }"#,
    ));
    assert_eq!(
        step(&workflow["jobs"]["build"], "Upload the site")["with"]["path"],
        json!("dist")
    );
    assert_eq!(
        workflow["jobs"]["build"]["steps"][0]["with"]["fetch-depth"],
        json!(0)
    );
    assert_eq!(
        workflow["jobs"]["build"]["env"]["MISE_TRUSTED_CONFIG_PATHS"],
        json!("${{ github.workspace }}")
    );
}

#[test]
fn dispatch_deploys_only_by_hand_on_main() {
    let workflow = workflow(&render(PAGES));
    let condition = "github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main'";
    assert_eq!(workflow["jobs"]["deploy"]["if"], json!(condition));
    assert_eq!(
        step(&workflow["jobs"]["build"], "Configure GitHub Pages")["if"],
        json!(condition)
    );
    assert_eq!(
        step(&workflow["jobs"]["build"], "Upload the site")["if"],
        json!(condition)
    );
}

#[test]
fn push_deploys_on_every_push_to_main() {
    let workflow = workflow(&render(
        r#"pages = new { buildTask = "build"; deploy = "push" }"#,
    ));
    let condition = "github.event_name == 'push' && github.ref == 'refs/heads/main'";
    assert_eq!(workflow["jobs"]["deploy"]["if"], json!(condition));
    assert_eq!(
        step(&workflow["jobs"]["build"], "Upload the site")["if"],
        json!(condition)
    );
}

#[test]
fn only_the_deploy_job_holds_the_pages_permissions_and_the_github_pages_environment() {
    let workflow = workflow(&render(PAGES));
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    let build = &workflow["jobs"]["build"];
    assert!(build.get("permissions").is_none());
    assert!(build.get("environment").is_none());
    let deploy = &workflow["jobs"]["deploy"];
    assert_eq!(
        deploy["permissions"],
        json!({ "pages": "write", "id-token": "write" })
    );
    assert_eq!(
        deploy["environment"],
        json!({
            "name": "github-pages",
            "url": "${{ steps.deployment.outputs.page_url }}"
        })
    );
    assert_eq!(deploy["needs"], json!(["build"]));
    assert_eq!(
        step(deploy, "Deploy to GitHub Pages")["id"],
        json!("deployment")
    );
}

#[test]
fn the_builtin_uses_the_five_pins_and_no_escape_hatch() {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {PAGES} }}\n\
         workflows {{ [\"pages\"] = Builtins.pages(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("pages-only.pkl");
    std::fs::write(&config, text).unwrap();
    let contract = eval(&config).unwrap();
    expect_pins(
        &contract["pins"],
        &[
            "actions/checkout",
            "jdx/mise-action",
            "actions/configure-pages",
            "actions/upload-pages-artifact",
            "actions/deploy-pages",
        ],
    );
    assert_eq!(contract["escapeHatch"]["uses"], 0);
}

#[test]
fn the_rendered_workflow_passes_actionlint() {
    let contract = render(PAGES);
    let text = content(&contract, workflow_path!("repo-pages.yml"));
    assert_eq!(actionlint(&[(workflow_path!("repo-pages.yml"), text)]), "");
}

#[test]
fn dependabot_excludes_the_pages_workflow_it_renders() {
    // Leaving zizmor out gives the github-actions entry something to scan, so Dependabot renders the list.
    let contract = render(&format!("{PAGES}\nwithout {{ \"zizmor\" }}"));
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
            .contains(&json!(workflow_path!("repo-pages.yml")))
    );
}

#[test]
fn leaving_pages_out_with_no_pages_option_changes_nothing() {
    let plain = render("");
    let left_out = render("without { \"pages\" }");
    assert_eq!(plain, left_out);
}

#[test]
fn pages_set_while_the_builtin_is_left_out_is_refused() {
    let error = error_of(&format!("{PAGES}\nwithout {{ \"pages\" }}"));
    assert!(
        error.contains("options.pages is set but options.without leaves out \"pages\""),
        "{error}"
    );
}

#[test]
fn a_needs_entry_that_is_not_a_job_id_is_refused() {
    let error = error_of(r#"pages = new { needs { "gate job" } }"#);
    assert!(
        error.contains("options.pages.needs has the job id \"gate job\""),
        "{error}"
    );
    assert!(error.contains("not a GitHub job id"), "{error}");
}

#[test]
fn a_needs_entry_listed_twice_is_refused() {
    let error = error_of(r#"pages = new { needs { "gate"; "gate" } }"#);
    assert!(
        error.contains("options.pages.needs lists a job more than once: gate"),
        "{error}"
    );
}

#[test]
fn an_empty_build_task_or_artifact_path_is_refused() {
    let build = error_of(r#"pages = new { buildTask = "  " }"#);
    assert!(
        build.contains("options.pages.buildTask is empty"),
        "{build}"
    );
    let artifact = error_of(r#"pages = new { artifactPath = "" }"#);
    assert!(
        artifact.contains("options.pages.artifactPath is empty"),
        "{artifact}"
    );
    let install = error_of(r#"pages = new { installTask = "" }"#);
    assert!(
        install.contains("options.pages.installTask is empty"),
        "{install}"
    );
}

#[test]
fn calling_the_builtin_with_pages_unset_fails_with_a_clear_message() {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\" }}\n\
         workflows {{ [\"pages\"] = Builtins.pages(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("pages-empty.pkl");
    std::fs::write(&config, text).unwrap();
    let error = eval(&config).expect_err("pages is not set");
    assert!(error.contains("options.pages is not set"), "{error}");
    assert!(
        error.contains("let standardWorkflows leave the builtin out"),
        "{error}"
    );
}

// #310: the folder the build writes is output, so the rendered .gitignore ignores it, once, and only when the site is built.
#[test]
fn the_gitignore_ignores_the_artifact_path_once_and_only_with_a_site() {
    let site = render(PAGES);
    let gitignore = content(&site, ".gitignore");
    assert_eq!(gitignore.matches("\npublic/\n").count(), 1, "{gitignore}");
    let dist = render(r#"pages = new { buildTask = "build"; artifactPath = "dist" }"#);
    let already = content(&dist, ".gitignore");
    assert_eq!(already.matches("dist/\n").count(), 1, "{already}");
    let plain = render("");
    let none = content(&plain, ".gitignore");
    assert!(!none.contains("public/"), "{none}");
}
