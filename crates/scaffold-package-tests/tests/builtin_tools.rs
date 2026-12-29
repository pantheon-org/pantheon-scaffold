//! The tools each rendered Builtin runs (`builtinTools`) and the duplicates a repository ignores (`duplicateIgnore`), as the
//! package renders them into the contract for the duplicate check of `migrate` and `check` (ADR-0049, #577).

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const COMPOSITION: &str = "workflows { ...Builtins.standardWorkflows(options) }\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n}";

fn render(options: &str) -> Value {
    let dir = temp_dir();
    let config = dir.path().join("tools.pkl");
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

fn names(contract: &Value) -> Vec<String> {
    contract["builtinTools"]
        .as_array()
        .map(|tools| {
            tools
                .iter()
                .map(|t| t["name"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn rendered_builtins(contract: &Value) -> BTreeSet<String> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| f["builtins"].as_array().cloned().unwrap_or_default())
        .map(|b| b.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_contract_lists_the_tools_of_the_builtins_it_renders_in_name_order() {
    let contract = render("");
    let listed = names(&contract);
    assert!(listed.contains(&"aislop".to_owned()), "{listed:?}");
    assert!(listed.contains(&"ctxharness".to_owned()), "{listed:?}");
    let mut sorted = listed.clone();
    sorted.sort();
    assert_eq!(listed, sorted, "in name order");
    let rendered = rendered_builtins(&contract);
    for name in &listed {
        assert!(
            rendered.contains(name),
            "{name} is listed but renders no file"
        );
    }
    let aislop = contract["builtinTools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "aislop")
        .unwrap();
    assert_eq!(aislop["commands"], json!(["aislop"]));
    assert_eq!(aislop["actions"], json!(["scanaislop/aislop"]));
    let agnix = contract["builtinTools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "agnix")
        .unwrap();
    assert!(agnix.get("actions").is_none(), "an empty list is left out");
    assert_eq!(aislop["recipe"], "analysis");
    let tools = contract["builtinTools"].as_array().unwrap();
    let ctxharness = tools.iter().find(|t| t["name"] == "ctxharness").unwrap();
    assert_eq!(ctxharness["recipe"], "analysis");
    assert!(
        tools.iter().any(|t| t.get("recipe").is_none()),
        "a builtin in no recipe names none"
    );
}

#[test]
fn a_builtin_left_out_has_no_tools_in_the_contract() {
    let contract = render("without { \"aislop\" }");
    assert!(!names(&contract).contains(&"aislop".to_owned()));
    assert!(names(&contract).contains(&"ctxharness".to_owned()));
}

#[test]
fn every_builtin_in_the_table_is_a_builtin_of_the_package() {
    let table = std::fs::read_to_string(root().join("pkl/BuiltinTools.pkl")).unwrap();
    let keys: Vec<&str> = table
        .lines()
        .filter_map(|line| line.trim().strip_prefix("[\""))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert!(keys.len() >= 5, "{keys:?}");
    for key in keys {
        assert!(
            root().join("pkl/Builtins").join(key).is_dir(),
            "{key} is not a folder under pkl/Builtins"
        );
    }
}

#[test]
fn the_duplicate_ignore_option_reaches_the_contract_only_when_set() {
    assert!(render("").get("duplicateIgnore").is_none());
    let contract = render("duplicateIgnore { \".github/workflows/ai-hygiene.yml\" }");
    assert_eq!(
        contract["duplicateIgnore"],
        json!([workflow_path!("ai-hygiene.yml")])
    );
}

#[test]
fn the_local_files_option_reaches_the_contract_only_when_set_even_when_empty() {
    assert!(render("").get("localFiles").is_none());
    assert_eq!(render("localFiles {}")["localFiles"], json!([]));
    let contract =
        render("localFiles { [\".github/scripts/own.sh\"] = \"only this repository needs it\" }");
    assert_eq!(
        contract["localFiles"],
        json!([{ "path": ".github/scripts/own.sh", "reason": "only this repository needs it" }])
    );
}

#[test]
fn a_local_file_with_a_blank_reason_stops_the_render() {
    let dir = temp_dir();
    let config = dir.path().join("blank.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\noptions {{\n  localFiles {{ [\".github/scripts/own.sh\"] = \"  \" }}\n}}\n",
            root = root().display()
        ),
    )
    .unwrap();
    let error = eval(&config)
        .expect_err("a blank reason is refused")
        .to_string();
    assert!(error.contains("isBlank"), "{error}");
}
