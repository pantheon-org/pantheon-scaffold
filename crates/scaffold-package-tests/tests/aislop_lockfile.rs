//! The aislop job installs aislop from a lockfile the package renders, so no run can pick a version nobody has seen (#949).

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const COMPOSITION: &str = "workflows { ...Builtins.standardWorkflows(options) }\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n}";

const PACKAGE: &str = ".github/aislop/package.json";
const LOCK: &str = ".github/aislop/package-lock.json";

fn render(options: &str) -> Value {
    let dir = temp_dir();
    let config = dir.path().join("aislop.pkl");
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

#[test]
fn the_job_installs_from_the_lockfile_without_scripts_and_runs_that_copy() {
    for (options, workflow) in [
        ("", workflow_path!("scan-analysis.yml")),
        (
            "workflowLayout { [\"analysis\"] = \"separate\" }",
            workflow_path!("scan-aislop.yml"),
        ),
    ] {
        let contract = render(options);
        let text = content(&contract, workflow);
        for wanted in [
            "cp .github/aislop/package.json .github/aislop/package-lock.json \"$RUNNER_TEMP/aislop/\"",
            "npm ci --ignore-scripts --no-audit --no-fund",
            "\"$RUNNER_TEMP/aislop/node_modules/.bin/aislop\" ci . --human",
        ] {
            assert!(text.contains(wanted), "{workflow}: no {wanted}\n{text}");
        }
        for banned in [
            "scanaislop/aislop@",
            "npm exec",
            "npm install",
            "npx aislop",
        ] {
            assert!(!text.contains(banned), "{workflow}: {banned}");
        }
    }
}

#[test]
fn the_lockfile_and_its_package_file_are_owned_by_the_aislop_builtin() {
    let contract = render("");
    for path in [PACKAGE, LOCK] {
        let found = file(&contract, path).unwrap_or_else(|| panic!("{path} is not rendered"));
        assert_eq!(found["class"], "owned", "{path}");
        assert_eq!(found["builtins"], serde_json::json!(["aislop"]), "{path}");
    }
    let without = render("without { \"aislop\" }");
    assert!(file(&without, PACKAGE).is_none() && file(&without, LOCK).is_none());
}

#[test]
fn every_locked_package_has_a_hash_comes_from_the_npm_registry_and_runs_no_script() {
    let contract = render("");
    let version = json(&contract, PACKAGE)["dependencies"]["aislop"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        version.chars().all(|c| c.is_ascii_digit() || c == '.'),
        "an exact version, not a range: {version}"
    );
    let lock = json(&contract, LOCK);
    let packages = lock["packages"].as_object().unwrap();
    assert_eq!(packages[""]["dependencies"]["aislop"], version.as_str());
    assert_eq!(packages["node_modules/aislop"]["version"], version.as_str());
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
