//! The aislop job has mise install aislop from a lock the package renders, so no run can pick a version nobody has seen (#949, #976).

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const COMPOSITION: &str = "workflows { ...Builtins.standardWorkflows(options) }\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n}";

const CONFIG: &str = ".scaffold/mise/mise.toml";
const LOCK: &str = ".scaffold/mise/mise.lock";
const GRAPH: &str = ".scaffold/mise/.mise/locks/npm-aislop";

/// The one release of a dependency that mise's trust policy would refuse, named with its version (ADR-0091).
const TRUSTED_BY_HAND: &str = "trust_policy_excludes = [\"expo-doctor@1.20.6\"]";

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

fn version(contract: &Value) -> &str {
    content(contract, CONFIG)
        .split("\"npm:aislop\" = { version = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("mise.toml names one exact version")
}

/// The paths of the dependency graph the lock names.
fn graph(contract: &Value) -> [String; 2] {
    let folder = content(contract, LOCK)
        .split("path = \".mise/locks/npm-aislop/")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the lock names the graph");
    ["aube-lock.yaml", "package.json"].map(|file| format!("{GRAPH}/{folder}/{file}"))
}

#[test]
fn the_job_installs_with_mise_from_the_lock_outside_the_checkout_and_runs_that_copy() {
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
            "jdx/mise-action@",
            "cp -R .scaffold/mise \"$RUNNER_TEMP/ci-mise\"",
            "mise -C \"$RUNNER_TEMP/ci-mise\" install --locked node npm:aislop",
            "mise -C \"$RUNNER_TEMP/ci-mise\" which aislop",
            "\"$AISLOP_BIN\" ci . --human",
        ] {
            assert!(text.contains(wanted), "{workflow}: no {wanted}\n{text}");
        }
        for banned in [
            "scanaislop/aislop@",
            "npm ci",
            "npm exec",
            "npm install",
            "npx aislop",
            "mise x ",
        ] {
            assert!(!text.contains(banned), "{workflow}: {banned}");
        }
    }
}

#[test]
fn the_config_and_lock_are_shared_and_the_graph_is_the_builtins_own() {
    let contract = render("");
    let [graph_lock, package] = graph(&contract);
    for (path, builtins) in [
        (CONFIG, serde_json::json!(["aislop", "ctxharness"])),
        (LOCK, serde_json::json!(["aislop", "ctxharness"])),
        (graph_lock.as_str(), serde_json::json!(["aislop"])),
        (package.as_str(), serde_json::json!(["aislop"])),
    ] {
        let found = file(&contract, path).unwrap_or_else(|| panic!("{path} is not rendered"));
        assert_eq!(found["class"], "owned", "{path}");
        assert_eq!(found["builtins"], builtins, "{path}");
    }
    let without = render("without { \"aislop\" }");
    for path in [&graph_lock, &package] {
        assert!(file(&without, path).is_none(), "{path}");
    }
    for path in [CONFIG, LOCK] {
        assert!(!content(&without, path).contains("aislop"), "{path}");
    }
    let neither = render("without { \"aislop\"; \"ctxharness\" }");
    for path in [CONFIG, LOCK] {
        assert!(file(&neither, path).is_none(), "{path}");
    }
}

#[test]
fn the_locked_version_is_the_one_tools_pkl_names_and_the_lock_vouches_for_the_graph() {
    let contract = render("");
    let version = version(&contract);
    let tools = std::fs::read_to_string(root().join("pkl/Tools.pkl")).unwrap();
    assert!(
        tools.contains(&format!("const aislop: String = \"{version}\"")),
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
fn every_package_of_the_graph_has_a_hash_and_none_names_another_source_or_runs_a_script() {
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
fn the_trust_policy_stays_on_and_excepts_one_release() {
    let contract = render("");
    let config = content(&contract, CONFIG);
    assert!(config.contains(TRUSTED_BY_HAND), "{config}");
    assert_eq!(config.matches("trust_policy_excludes").count(), 1);
    assert!(!config.contains("trust_policy =") && !config.contains("trust_policy="));
}

#[test]
fn renovate_leaves_the_rendered_copy_alone() {
    let contract = render("updater = \"renovate\"");
    let config = content(&contract, ".github/renovate.json5");
    assert!(config.contains(&format!("\"{CONFIG}\"")), "{config}");
}

#[test]
fn node_and_mise_have_one_version_and_no_job_sets_up_node_its_own_way() {
    let contract = render("");
    let tools = std::fs::read_to_string(root().join("pkl/Tools.pkl")).unwrap();
    let node = content(&contract, CONFIG)
        .split("\nnode = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("mise.toml pins node");
    assert!(
        tools.contains(&format!("const node: String = \"{node}\"")),
        "{node}"
    );
    let workflow = content(&contract, workflow_path!("scan-analysis.yml"));
    assert!(!workflow.contains("actions/setup-node@"), "{workflow}");
    let steps = workflow.matches("jdx/mise-action@").count();
    let version = tools
        .split("const mise: String = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    assert!(steps >= 2);
    assert!(workflow.matches(&format!("version: {version}")).count() >= steps);
}
