//! The ctxharness job installs from a lockfile the package renders, and nothing it installs runs beside a write token (#964).

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const COMPOSITION: &str = "workflows { ...Builtins.standardWorkflows(options) }\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n}";

const CONFIG: &str = ".scaffold/mise/mise.toml";
const LOCK: &str = ".scaffold/mise/mise.lock";
const GRAPH: &str = ".scaffold/mise/.mise/locks/npm-ctxharness";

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
fn the_job_installs_with_mise_from_the_lock_outside_the_checkout_and_runs_that_copy() {
    for (layout, workflow) in LAYOUTS {
        let contract = render(layout);
        let text = content(&contract, workflow);
        for wanted in [
            "jdx/mise-action@",
            "cp -R .scaffold/mise \"$RUNNER_TEMP/ci-mise\"",
            "mise -C \"$RUNNER_TEMP/ci-mise\" install --locked node npm:ctxharness",
            "mise -C \"$RUNNER_TEMP/ci-mise\" which ctxharness",
        ] {
            assert!(text.contains(wanted), "{workflow}: no {wanted}\n{text}");
        }
        let script = content(&contract, ".github/scripts/ctxharness-report.sh");
        let jobs = jobs(&contract, workflow);
        let runs = steps(&jobs["ctxharness"])
            .iter()
            .filter_map(|s| s["run"].as_str())
            .chain([script])
            .collect::<String>();
        for banned in ["npm ", "npx ", "mise x "] {
            assert!(!runs.contains(banned), "{workflow}: {banned}");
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

/// The paths of the dependency graph of the locked version.
fn graph(contract: &Value) -> [String; 2] {
    let config = content(contract, CONFIG);
    let version = config
        .lines()
        .find_map(|l| l.strip_prefix("\"npm:ctxharness\" = \""))
        .and_then(|l| l.strip_suffix('"'))
        .expect("mise.toml names one exact version");
    ["aube-lock.yaml", "package.json"].map(|file| format!("{GRAPH}/{version}/{file}"))
}

#[test]
fn the_config_and_lock_are_shared_and_the_graph_is_the_builtins_own() {
    let contract = render("");
    let [graph_lock, package] = graph(&contract);
    for (path, builtins) in [
        (CONFIG, serde_json::json!(["aislop", "ctxharness"])),
        (LOCK, serde_json::json!(["aislop", "ctxharness"])),
        (graph_lock.as_str(), serde_json::json!(["ctxharness"])),
        (package.as_str(), serde_json::json!(["ctxharness"])),
    ] {
        let found = file(&contract, path).unwrap_or_else(|| panic!("{path} is not rendered"));
        assert_eq!(found["class"], "owned", "{path}");
        assert_eq!(found["builtins"], builtins, "{path}");
    }
    let without = render("without { \"ctxharness\" }");
    for path in [&graph_lock, &package] {
        assert!(file(&without, path).is_none(), "{path}");
    }
    for path in [CONFIG, LOCK] {
        assert!(!content(&without, path).contains("ctxharness"), "{path}");
    }
    let neither = render("without { \"aislop\"; \"ctxharness\" }");
    for path in [CONFIG, LOCK] {
        assert!(file(&neither, path).is_none(), "{path}");
    }
}

#[test]
fn the_locked_version_is_the_one_tools_pkl_names_and_the_lock_vouches_for_the_graph() {
    let contract = render("");
    let [graph_lock, _] = graph(&contract);
    let version = graph_lock.rsplit('/').nth(1).unwrap();
    let tools = std::fs::read_to_string(root().join("pkl/Tools.pkl")).unwrap();
    assert!(
        tools.contains(&format!("const ctxharness: String = \"{version}\"")),
        "Tools.pkl names the locked version {version}"
    );
    let lock = content(&contract, LOCK);
    assert!(lock.contains(&format!("version = \"{version}\"")), "{lock}");
    let digest = lock
        .split("digest = \"sha256:")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the lock holds a digest of the graph");
    assert_eq!(digest.len(), 64);
}

#[test]
fn every_package_of_the_graph_has_a_hash_and_none_names_another_source() {
    let contract = render("");
    let [graph_lock, _] = graph(&contract);
    let text = content(&contract, &graph_lock);
    let packages: Vec<&str> = text
        .split("\npackages:\n")
        .nth(1)
        .and_then(|rest| rest.split("\nsnapshots:\n").next())
        .expect("a pnpm lock lists its packages")
        .lines()
        .filter(|l| l.trim_start().starts_with("resolution:"))
        .collect();
    assert!(packages.len() > 1);
    assert_eq!(packages.len(), text.matches("\n    resolution:").count());
    for resolution in packages {
        assert!(resolution.contains("integrity: sha512-"), "{resolution}");
        assert!(!resolution.contains("tarball:"), "{resolution}");
    }
    for config in [content(&contract, CONFIG), content(&contract, &graph_lock)] {
        assert!(!config.contains("allowBuilds") && !config.contains("onlyBuiltDependencies"));
    }
}

#[test]
fn renovate_leaves_the_rendered_copy_alone() {
    let contract = render("updater = \"renovate\"");
    let config = content(&contract, ".github/renovate.json5");
    assert!(config.contains(&format!("\"{CONFIG}\"")), "{config}");
}
