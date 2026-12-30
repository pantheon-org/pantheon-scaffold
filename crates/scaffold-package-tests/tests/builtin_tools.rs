//! The tools each Builtin runs (`builtinTools`) and the duplicates a repository ignores (`duplicateIgnore`), as the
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
    for tool in contract["builtinTools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        assert_ne!(
            rendered.contains(name),
            tool.get("switchOn").is_some(),
            "{name} renders a file, or says how to switch it on"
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

/// The entry of one Builtin, or `None`.
fn entry(contract: &Value, name: &str) -> Option<Value> {
    contract["builtinTools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == name)
        .cloned()
}

fn switch_on(options: &str, name: &str) -> Option<String> {
    entry(&render(options), name)?["switchOn"]
        .as_str()
        .map(str::to_owned)
}

#[test]
fn a_builtin_that_is_off_says_how_to_switch_it_on() {
    let off = render("without { \"aislop\" }");
    let how = |name: &str| entry(&off, name).unwrap()["switchOn"].clone();
    assert_eq!(how("aislop"), "remove \"aislop\" from options.without");
    assert_eq!(how("codeql"), "set `codeql = true` in options");
    assert_eq!(how("shell-scripts"), "set `shellScripts = true` in options");
    assert_eq!(how("actions-lock"), "set `actionsLock = true` in options");
    assert_eq!(how("biome"), "set `biome = true` in options");
    assert_eq!(how("markdownlint"), "set `markdownlint = true` in options");
    assert_eq!(entry(&off, "markdownlint").unwrap()["preferred"], "rumdl");
    assert!(
        entry(&off, "cargo-deny").is_none(),
        "only a Rust repository can have it"
    );
    assert_eq!(
        switch_on("markdownlint = true", "rumdl").as_deref(),
        Some("set `markdownlint = false` in options")
    );
    assert_eq!(
        switch_on("reviewBot = \"coderabbit\"", "pr-agent").as_deref(),
        Some("set `reviewBot = \"pr-agent\"` in options")
    );
}

/// The keys of one mapping of `BuiltinTools.pkl`, from its first line to the `}` that closes it.
fn keys_of(source: &str, mapping: &str) -> BTreeSet<String> {
    source
        .lines()
        .skip_while(|line| !line.starts_with(mapping))
        .take_while(|line| *line != "}")
        .filter_map(|line| line.strip_prefix("  [\""))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_builtin_has_a_tool_to_match_or_a_reason_for_none() {
    let source = std::fs::read_to_string(root().join("pkl/BuiltinTools.pkl")).unwrap();
    let table = keys_of(&source, "table:");
    let no_tool = keys_of(&source, "noTool:");
    assert!(
        table.len() >= 5 && no_tool.len() >= 5,
        "{table:?} {no_tool:?}"
    );
    let both: Vec<_> = table.intersection(&no_tool).collect();
    assert!(both.is_empty(), "in the table and in noTool: {both:?}");
    let listed: BTreeSet<String> = table.union(&no_tool).cloned().collect();
    let builtins: BTreeSet<String> = std::fs::read_dir(root().join("pkl/Builtins"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().join("Builtin.pkl").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let missing: Vec<_> = builtins.difference(&listed).collect();
    assert!(
        missing.is_empty(),
        "add to `table` in pkl/BuiltinTools.pkl, or to `noTool` with the reason: {missing:?}"
    );
    let unknown: Vec<_> = listed.difference(&builtins).collect();
    assert!(unknown.is_empty(), "not a Builtin: {unknown:?}");
}

#[test]
fn only_a_builtin_with_no_workflow_is_marked_hooks_only() {
    let contract = render("shellScripts = true\n  codeql = true\n  actionsLock = true");
    let with_workflow: BTreeSet<String> = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            f["path"]
                .as_str()
                .unwrap()
                .starts_with(".github/workflows/")
        })
        .flat_map(|f| f["builtins"].as_array().cloned().unwrap_or_default())
        .map(|b| b.as_str().unwrap().to_owned())
        .collect();
    for tool in contract["builtinTools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        let hooks_only = tool.get("hooksOnly").is_some();
        assert_ne!(with_workflow.contains(name), hooks_only, "{name}");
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
