//! Ported from `runner/test/templates.test.ts`: the structured assets the builtins still ship as Jinja templates, the configs generated
//! from Pkl code are content, and no builtin patches rendered text.

use regex::Regex;
use scaffold_package_tests::pkg::root;
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

struct Asset {
    builtin: String,
    file: String,
    path: PathBuf,
}

fn builtins() -> PathBuf {
    root().join("pkl/Builtins")
}

fn assets() -> Vec<Asset> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(builtins()).unwrap().flatten() {
        let dir = entry.path().join("assets");
        if !entry.path().is_dir() || !dir.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&dir).unwrap().flatten() {
            found.push(Asset {
                builtin: entry.file_name().to_string_lossy().into_owned(),
                file: file.file_name().to_string_lossy().into_owned(),
                path: file.path(),
            });
        }
    }
    found.sort_by(|a, b| (&a.builtin, &a.file).cmp(&(&b.builtin, &b.file)));
    found
}

#[test]
fn every_toml_yaml_and_json_asset_a_builtin_ships_is_a_jinja_template() {
    let structured = Regex::new(r"\.(toml|ya?ml|json)$").unwrap();
    let plain: Vec<String> = assets()
        .iter()
        .filter(|a| structured.is_match(&a.file))
        .map(|a| format!("{}/{}", a.builtin, a.file))
        .collect();
    assert_eq!(plain, Vec::<String>::new());
    assert!(!assets().is_empty(), "the builtins ship assets");
}

#[test]
fn the_mise_agnix_and_cargo_deny_configs_are_content_and_not_templates_or_context() {
    let dir = temp_dir();
    let config = dir.path().join("scaffold.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{\n  ecosystem = \"rust\"\n  toolchain = \"1.96.1\"\n  runnerVersion = \"9.9.9\"\n  skillName = \"demo-skill\"\n  crateName = \"demo\"\n}}\nfiles {{\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.miseFiles(options)\n}}\n",
            root = root().display()
        ),
    )
    .unwrap();
    let output = Command::new("pkl")
        .args(["eval", "-f", "json", "--allowed-resources", "file:,prop:"])
        .arg(&config)
        .output()
        .expect("pkl runs");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "",
        "pkl evaluates the config"
    );
    let contract: Value = serde_json::from_slice(&output.stdout).expect("pkl prints JSON");
    let files = contract["files"].as_array().expect("a contract has files");
    for path in ["mise.toml", ".mise.toml", ".agnix.toml", "deny.toml"] {
        let file = files
            .iter()
            .find(|f| f["path"] == path)
            .unwrap_or_else(|| panic!("{path} is rendered"));
        assert!(
            file.get("content").and_then(Value::as_str).is_some(),
            "{path} has content"
        );
        assert!(file.get("template").is_none(), "{path} has no template");
        assert!(file.get("context").is_none(), "{path} has no context");
    }
}

#[test]
fn no_asset_still_uses_an_at_at_name_at_at_placeholder() {
    let placeholder = Regex::new(r"@@[A-Z_]+@@").unwrap();
    let found: Vec<String> = assets()
        .iter()
        .filter(|a| placeholder.is_match(&std::fs::read_to_string(&a.path).unwrap_or_default()))
        .map(|a| format!("{}/{}", a.builtin, a.file))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn no_builtin_patches_rendered_text_with_replace_all_or_replace_first_a_variable_and_a_conditional_do_that_in_the_template()
 {
    let patch = Regex::new(r"\.replace(All|First)\(").unwrap();
    let mut modules: Vec<PathBuf> = std::fs::read_dir(builtins())
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.path().join("Builtin.pkl"))
        .filter(|p| p.exists())
        .collect();
    modules.sort();
    assert!(!modules.is_empty(), "the builtins have modules");
    let found: Vec<&PathBuf> = modules
        .iter()
        .filter(|p| patch.is_match(&std::fs::read_to_string(p).unwrap()))
        .collect();
    assert_eq!(found, Vec::<&PathBuf>::new());
}
