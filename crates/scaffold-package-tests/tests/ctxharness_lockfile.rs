//! The ctxharness job installs from a lockfile the package renders, and nothing it installs runs beside a write token (#964).

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const COMPOSITION: &str = "workflows { ...Builtins.standardWorkflows(options) }\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n}";

const PACKAGE: &str = ".github/ctxharness/package.json";
const LOCK: &str = ".github/ctxharness/package-lock.json";

fn render(options: &str) -> Value {
    let dir = temp_dir();
    let config = dir.path().join("ctxharness.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{\n  ecosystem = \"typescript\"\n  runnerVersion = \"0.1.9\"\n  {options}\n}}\n{COMPOSITION}\n",
            root = root().display()
        ),
    )
    .unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn file<'a>(contract: &'a Value, path: &str) -> Option<&'a Value> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
}

fn content<'a>(contract: &'a Value, path: &str) -> &'a str {
    file(contract, path).unwrap_or_else(|| panic!("{path} is not rendered"))["content"]
        .as_str()
        .unwrap()
}

fn json(contract: &Value, path: &str) -> Value {
    serde_json::from_str(content(contract, path)).unwrap()
}

fn jobs(contract: &Value, workflow: &str) -> Value {
    scaffold_package_tests::parse_yaml(content(contract, workflow)).expect("the workflow parses")
        ["jobs"]
        .clone()
}

fn steps(job: &Value) -> &Vec<Value> {
    job["steps"].as_array().expect("a job has steps")
}

fn writes(job: &Value) -> bool {
    job["permissions"]
        .as_object()
        .is_some_and(|p| p.values().any(|v| v == "write"))
}

const LAYOUTS: [(&str, &str); 2] = [
    ("", workflow_path!("scan-analysis.yml")),
    (
        "workflowLayout { [\"analysis\"] = \"separate\" }",
        workflow_path!("ci-agent-docs.yml"),
    ),
];

#[test]
fn the_job_installs_from_the_lockfile_without_scripts_and_runs_that_copy() {
    for (layout, workflow) in LAYOUTS {
        let contract = render(layout);
        let text = content(&contract, workflow);
        for wanted in [
            "cp .github/ctxharness/package.json .github/ctxharness/package-lock.json \"$RUNNER_TEMP/ctxharness/\"",
            "cd \"$RUNNER_TEMP/ctxharness\" && npm ci --ignore-scripts --no-audit --no-fund",
            "${{ runner.temp }}/ctxharness/node_modules/.bin/ctxharness",
        ] {
            assert!(text.contains(wanted), "{workflow}: no {wanted}\n{text}");
        }
        let script = content(&contract, ".github/scripts/ctxharness-report.sh");
        for banned in ["npm exec", "npm install", "npx "] {
            assert!(!script.contains(banned), "the script: {banned}");
        }
    }
}

#[test]
fn only_a_job_that_installs_nothing_may_write() {
    for (layout, workflow) in LAYOUTS {
        for summary in ["", "checksSummary = false"] {
            let contract = render(&format!("{layout}\n  {summary}"));
            let jobs = jobs(&contract, workflow);
            let check = &jobs["ctxharness"];
            let report = &jobs["ctxharness-report"];
            assert!(!writes(check), "{workflow} {summary}: {check}");
            assert_eq!(report["needs"], json!(["ctxharness"]));
            assert_eq!(report["permissions"]["issues"], "write");
            for step in steps(report) {
                let run = step["run"].as_str().unwrap_or_default();
                assert!(
                    !run.contains("npm") && !run.contains("ctxharness-report.sh"),
                    "{run}"
                );
            }
            let take = steps(report)
                .iter()
                .find(|s| s["name"] == "Take the report")
                .expect("the report job takes the report");
            assert_eq!(take["with"]["path"], "${{ runner.temp }}/ctxharness-report");
        }
    }
}

#[test]
fn with_nothing_to_write_there_is_one_job_and_no_artifact() {
    for (layout, workflow) in LAYOUTS {
        let contract = render(&format!("{layout}\n  ctxharnessIssues = false"));
        assert!(jobs(&contract, workflow).get("ctxharness-report").is_none());
        assert!(!content(&contract, workflow).contains("ctxharness-state"));
        assert!(!content(&contract, workflow).contains("Hand the report"));
    }
}

#[test]
fn the_lockfile_and_its_package_file_are_owned_by_the_ctxharness_builtin() {
    let contract = render("");
    for path in [PACKAGE, LOCK] {
        let found = file(&contract, path).unwrap_or_else(|| panic!("{path} is not rendered"));
        assert_eq!(found["class"], "owned", "{path}");
        assert_eq!(found["builtins"], json!(["ctxharness"]), "{path}");
    }
    let without = render("without { \"ctxharness\" }");
    assert!(file(&without, PACKAGE).is_none() && file(&without, LOCK).is_none());
}

#[test]
fn every_locked_package_has_a_hash_comes_from_the_npm_registry_and_runs_no_script() {
    let contract = render("");
    let version = json(&contract, PACKAGE)["dependencies"]["ctxharness"]
        .as_str()
        .unwrap()
        .to_owned();
    let tools = std::fs::read_to_string(root().join("pkl/Tools.pkl")).unwrap();
    assert!(
        tools.contains(&format!("const ctxharness: String = \"{version}\"")),
        "Tools.pkl names the locked version {version}"
    );
    let lock = json(&contract, LOCK);
    let packages = lock["packages"].as_object().unwrap();
    assert_eq!(
        packages["node_modules/ctxharness"]["version"],
        version.as_str()
    );
    for (name, package) in packages.iter().filter(|(name, _)| !name.is_empty()) {
        let resolved = package["resolved"].as_str().unwrap_or_default();
        let integrity = package["integrity"].as_str().unwrap_or_default();
        assert!(
            resolved.starts_with("https://registry.npmjs.org/"),
            "{name}: {resolved}"
        );
        assert!(integrity.starts_with("sha512-"), "{name}: {integrity}");
        assert!(package.get("hasInstallScript").is_none(), "{name}");
    }
}

#[test]
fn renovate_leaves_the_rendered_lockfile_alone() {
    let contract = render("updater = \"renovate\"");
    let config = content(&contract, ".github/renovate.json5");
    assert!(config.contains(&format!("\"{PACKAGE}\"")), "{config}");
}
