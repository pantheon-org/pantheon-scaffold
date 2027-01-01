//! Each Builtin declares its own CI tool, and `.scaffold/mise/` is composed from the declarations (ADR-0093, #995).

use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const CONFIG: &str = ".scaffold/mise/mise.toml";
const LOCK: &str = ".scaffold/mise/mise.lock";

const TOOL: &str = r##"new Ci.Tool {
  key = "npm:extra"
  bin = "extra"
  version = "1.2.3"
  lock = "[[tools.\"npm:extra\"]]\nversion = \"1.2.3\"\naube = { path = \".mise/locks/npm-extra/1.2.3\" }\n"
  graph { ["package.json"] = "{}\n" }
}"##;

/// The files of this package's tooling, as a Preset leaves them after declaring `TOOL` under `name`.
fn preset(name: &str, options: &str) -> Value {
    let dir = temp_dir();
    let config = dir.path().join("preset.pkl");
    let package = format!("file://{}/pkl", root().display());
    std::fs::write(
        &config,
        format!(
            "amends \"{package}/Config.pkl\"\nimport \"{package}/Builtins.pkl\"\nimport \"{package}/Builtins/mise/Ci.pkl\"\noptions {{\n  ecosystem = \"typescript\"\n  runnerVersion = \"0.1.9\"\n  {options}\n}}\nfiles = Ci.withTool(Builtins.toolingFiles(options), \"{name}\", {TOOL})\n"
        ),
    )
    .unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{name} {options}: {e}"))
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

#[test]
fn a_builtin_that_declares_a_tool_is_composed_without_being_named_elsewhere() {
    let builtins = root().join("pkl/Builtins");
    let declaring: Vec<String> = std::fs::read_dir(&builtins)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|folder| folder.join("CiTool.pkl").is_file())
        .map(|folder| folder.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(!declaring.is_empty());
    // An opt-in Builtin's tool renders only once its option is on, which `rust_unused_deps.rs` covers.
    let npm: Vec<&String> = declaring
        .iter()
        .filter(|name| {
            std::fs::read_to_string(builtins.join(name).join("CiTool.pkl"))
                .unwrap()
                .contains(&format!("\"npm:{name}\""))
        })
        .collect();
    let composer = std::fs::read_to_string(builtins.join("mise/Ci.pkl")).unwrap();
    for name in &declaring {
        assert!(!composer.contains(name), "Ci.pkl names {name}");
    }
    let contract = preset("extra", "");
    assert!(!npm.is_empty());
    for name in npm {
        assert!(content(&contract, CONFIG).contains(&format!("\"npm:{name}\"")));
        assert!(content(&contract, LOCK).contains(&format!("[[tools.\"npm:{name}\"]]")));
    }
}

#[test]
fn a_preset_adds_a_tool_beside_the_builtins_ones() {
    let contract = preset("extra", "");
    assert!(content(&contract, CONFIG).contains("\"npm:extra\" = \"1.2.3\""));
    assert!(content(&contract, CONFIG).contains("\"npm:aislop\""));
    assert!(content(&contract, LOCK).contains("[[tools.\"npm:extra\"]]"));
    let graph = ".scaffold/mise/.mise/locks/npm-extra/1.2.3/package.json";
    assert_eq!(content(&contract, graph), "{}\n");
}

#[test]
fn a_preset_adds_a_tool_when_no_builtin_declares_one() {
    let contract = preset("extra", "without { \"aislop\"; \"ctxharness\" }");
    assert!(content(&contract, CONFIG).contains("\nnode = \""));
    assert!(content(&contract, CONFIG).contains("\"npm:extra\""));
    assert!(!content(&contract, LOCK).contains("aislop"));
}

#[test]
fn a_preset_replaces_a_builtins_tool_with_its_lock_and_graph() {
    let contract = preset("aislop", "");
    assert!(!content(&contract, CONFIG).contains("npm:aislop"));
    assert!(!content(&contract, LOCK).contains("npm:aislop"));
    let paths: Vec<&str> = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["path"].as_str())
        .collect();
    assert!(!paths.iter().any(|p| p.contains("npm-aislop")), "{paths:?}");
    assert_eq!(
        file(&contract, CONFIG).unwrap()["builtins"],
        json!(["aislop", "ctxharness"])
    );
}
