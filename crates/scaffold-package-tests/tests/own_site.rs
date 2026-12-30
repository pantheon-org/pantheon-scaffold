//! This repository's own documentation site (#1018, ADR-0097): `options.astroSite` in `.scaffold.pkl` lists the published pages,
//! `presets/site-runner.pkl` installs the Rust toolchain in the `pages` workflow, and the three tasks are written by hand in `mise.toml`,
//! because this repository leaves the mise builtin out. `site:build` builds the runner from the checkout, so these tests hold the
//! hand-written tasks to the ones the builtin gives a consumer.

use std::sync::LazyLock;

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, eval, eval_with, file, read, root};
use scaffold_package_tests::repo::temp_dir;
use scaffold_package_tests::{parse_toml, parse_yaml};
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("repo-pages.yml");
const RELEASED_RUNNER: &str = "pantheon-scaffold ";
const CHECKOUT_RUNNER: &str = "cargo run -q -p scaffold-cli --locked -- ";

static ROOT_CONTRACT: LazyLock<Value> =
    LazyLock::new(|| eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}")));

/// `mise.toml`, or the `.mise.toml` a consumer with a Bun site gets, as JSON.
fn own_mise() -> Value {
    serde_json::to_value(parse_toml(&read("mise.toml"))).unwrap()
}

fn consumer_mise() -> Value {
    let dir = temp_dir();
    let path = dir.path().join("scaffold.pkl");
    let config = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; astroSite = new {{ runtime = \"bun\" }} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.miseFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    std::fs::write(&path, config).unwrap();
    let contract = eval_with(&path, false, "").unwrap_or_else(|e| panic!("{e}"));
    serde_json::to_value(parse_toml(content(&contract, ".mise.toml"))).unwrap()
}

fn workflow() -> Value {
    parse_yaml(content(&ROOT_CONTRACT, WORKFLOW)).expect("the workflow parses")
}

#[test]
fn the_site_publishes_the_landing_page_and_the_fourteen_adopter_pages() {
    let site: Value = serde_json::from_str(content(&ROOT_CONTRACT, "site/site.json")).unwrap();
    let pages: Vec<&str> = site["sections"]
        .as_array()
        .expect("the site lists its sections")
        .iter()
        .flat_map(|section| section["pages"].as_array().expect("a section lists pages"))
        .map(|page| page["path"].as_str().expect("a page has a path"))
        .collect();
    assert_eq!(
        pages,
        [
            "docs/index.md",
            "docs/adopting.md",
            "docs/runner-install.md",
            "docs/init.md",
            "docs/migrate.md",
            "docs/doctor.md",
            "docs/check-in-ci.md",
            "docs/runner-upgrade.md",
            "docs/feature-toggles.md",
            "docs/presets.md",
            "docs/workflow-layer.md",
            "docs/tooling-layer.md",
            "docs/cli-reference.md",
            "docs/runner-lifecycle.md",
            "docs/runner-safety.md",
        ]
    );
    assert_eq!(
        file(&ROOT_CONTRACT, "site/site.json")["builtins"],
        json!(["astro-site"])
    );
}

#[test]
fn the_tasks_are_the_builtins_with_the_runner_of_this_checkout() {
    let own = own_mise();
    let consumer = consumer_mise();
    for name in ["site:install", "site:build", "site:preview"] {
        let mut expected = consumer["tasks"][name].clone();
        // `[tools]` pins Bun here, and the next test holds that pin to the package's.
        let task = expected.as_object_mut().expect("the builtin has the task");
        task.remove("tools").expect("the builtin's task names Bun");
        if let Some(prepare) = expected["run"].get_mut(0) {
            let command = prepare.as_str().expect("a command");
            assert!(command.starts_with(RELEASED_RUNNER), "{command}");
            *prepare = json!(command.replacen(RELEASED_RUNNER, CHECKOUT_RUNNER, 1));
        }
        assert_eq!(own["tasks"][name], expected, "{name}");
    }
}

#[test]
fn the_site_builds_on_the_bun_the_package_pins_for_a_consumer() {
    assert_eq!(
        own_mise()["tools"]["bun"],
        consumer_mise()["tasks"]["site:build"]["tools"]["bun"]
    );
}

#[test]
fn the_build_job_installs_the_toolchain_and_then_runs_the_site_tasks() {
    let workflow = workflow();
    let job = &workflow["jobs"]["build"];
    assert_eq!(job["name"], "Build site");
    assert_eq!(job["env"]["MISE_DISABLE_TOOLS"], "rust");
    let steps = job["steps"].as_array().unwrap();
    let position = |name: &str| {
        steps
            .iter()
            .position(|step| step["name"] == name)
            .unwrap_or_else(|| panic!("no step {name}: {job}"))
    };
    let rust = position("Install the Rust toolchain");
    let build = position("Build the site");
    assert_eq!(rust + 1, build);
    assert_eq!(steps[build]["env"]["BUILD_TASK"], "site:build");
    let toolchain = parse_toml(&read("rust-toolchain.toml"));
    let version = toolchain["toolchain"]["channel"].as_str().unwrap();
    assert_eq!(
        steps[rust]["run"],
        format!("rustup toolchain install {version} --profile minimal\nrustup default {version}")
    );
}

#[test]
fn every_pull_request_builds_the_site_and_every_push_to_main_publishes_it() {
    let workflow = workflow();
    assert_eq!(workflow["on"]["pull_request"], json!({}));
    assert_eq!(workflow["on"]["push"]["branches"], json!(["main"]));
    let publishes = "github.event_name == 'push' && github.ref == 'refs/heads/main'";
    let jobs = &workflow["jobs"];
    assert_eq!(jobs["deploy"]["if"], publishes);
    let steps = jobs["build"]["steps"].as_array().unwrap();
    let step = |name: &str| {
        steps
            .iter()
            .find(|step| step["name"] == name)
            .unwrap_or_else(|| panic!("no step {name}"))
    };
    assert_eq!(step("Configure GitHub Pages")["if"], publishes);
    let upload = step("Upload the site");
    assert_eq!(upload["if"], publishes);
    assert_eq!(upload["with"]["path"], "site/dist");
}
