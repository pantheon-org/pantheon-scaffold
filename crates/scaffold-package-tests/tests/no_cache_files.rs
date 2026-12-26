//! The `no-cache-files` builtin: the workflow that fails when a tracked file sits under a cache or dependency folder, the script it runs with
//! the folder list of the ecosystem, and the `hk` pre-commit step that runs the same script on the staged files. On by default, so every
//! consumer gets it; `options.without` leaves all three out.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, asset_path, content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const WORKFLOW: &str = workflow_path!("ci-no-cache-files.yml");
const SCRIPT: &str = ".github/scripts/check-no-cache-files.sh";
const HK_SHARED: &str = ".github/hk.shared.pkl";
const SHARED: [&str; 3] = [".cache", ".pkl-gen/cache", ".rumdl_cache"];

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("no-cache-files.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

/// The folders on the script's `cache_dirs` line, the line the runner reads.
fn folders(contract: &Value) -> Vec<String> {
    let line = content(contract, SCRIPT)
        .lines()
        .find_map(|l| l.strip_prefix("cache_dirs=\""))
        .expect("the script has a cache_dirs line");
    line.trim_end_matches('"')
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn with_shared(ecosystem: &[&str]) -> Vec<String> {
    ecosystem
        .iter()
        .chain(SHARED.iter())
        .map(|s| (*s).to_owned())
        .collect()
}

#[test]
fn every_consumer_gets_the_workflow_the_script_and_the_hook_step_by_default() {
    let contract = render("");
    assert!(
        has_file(&contract, WORKFLOW),
        "the workflow is not rendered"
    );
    assert!(has_file(&contract, SCRIPT), "the script is not rendered");
    assert_eq!(mode(&contract, SCRIPT), "0755");
    assert!(
        content(&contract, HK_SHARED).contains("[\"no-cache-files\"]"),
        "the hk pre-commit step is not rendered"
    );
    assert!(
        content(&contract, HK_SHARED)
            .contains("bash .github/scripts/check-no-cache-files.sh {{files}}"),
        "the hk step runs the script on the staged files"
    );
}

#[test]
fn without_leaves_out_all_three() {
    let contract = render("without { \"no-cache-files\" }");
    assert!(!has_file(&contract, WORKFLOW));
    assert!(!has_file(&contract, SCRIPT));
    assert!(
        !content(&contract, HK_SHARED).contains("no-cache-files"),
        "the hk step points at a script that is not rendered"
    );
}

#[test]
fn the_folder_list_follows_the_ecosystem() {
    assert_eq!(
        folders(&render("")),
        with_shared(&["node_modules", "dist", "coverage"]),
        "typescript is the default"
    );
    assert_eq!(
        folders(&render(
            "ecosystem = \"rust\"; toolchain = \"1.96.1\"; skills = false; binary = false"
        )),
        with_shared(&["target", "mutants.out", "mutants.out.old"])
    );
    assert_eq!(
        folders(&render("ecosystem = \"python\"")),
        with_shared(&["__pycache__", ".venv", ".pytest_cache", "dist"])
    );
    assert_eq!(
        folders(&render("ecosystem = \"go\"")),
        with_shared(&["dist"])
    );
}

#[test]
fn the_script_is_a_template_whose_only_value_is_the_folder_list() {
    let asset = read(&asset_path("check-no-cache-files.sh.j2"));
    assert_eq!(asset.matches("{{").count(), 1, "one value");
    assert!(asset.contains("cache_dirs=\"{{ cacheDirs }}\"\n"));
    assert!(!asset.contains("{%") && !asset.contains("{#"));
    let contract = render("");
    assert_eq!(
        content(&contract, SCRIPT),
        asset.replace(
            "{{ cacheDirs }}",
            "node_modules dist coverage .cache .pkl-gen/cache .rumdl_cache"
        )
    );
}

#[test]
fn the_job_always_reports_and_reads_every_tracked_file() {
    let contract = render("");
    let workflow = parse_yaml(content(&contract, WORKFLOW)).expect("the workflow parses");
    assert_eq!(workflow["name"], "CI: No cache files");
    let job = &workflow["jobs"]["no-cache-files"];
    assert_eq!(job["name"], "No Cache Files", "the check context");
    assert_eq!(job["timeout-minutes"], 5);
    assert_eq!(workflow["permissions"], json!({ "contents": "read" }));
    for event in ["pull_request", "push"] {
        assert!(
            workflow["on"][event].get("paths").is_none(),
            "{event}: a required check must report on every pull request, so it cannot be path-filtered"
        );
    }
    let runs: Vec<&str> = job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["run"].as_str())
        .collect();
    assert_eq!(
        runs,
        ["bash .github/scripts/check-no-cache-files.sh --tracked"]
    );
}

#[test]
fn actionlint_passes_the_workflow() {
    let contract = render("");
    let out = actionlint(&[(WORKFLOW, content(&contract, WORKFLOW))]);
    assert!(out.trim().is_empty(), "{out}");
}
