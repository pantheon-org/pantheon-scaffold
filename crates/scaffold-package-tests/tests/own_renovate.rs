//! This repository's own Renovate rules for the fnox guide (#721): `presets/renovate.pkl` adds a custom manager for the
//! fnox and age versions in the `#MISE tools=` header of the guide's script, groups each tool's `mise.toml` and header
//! updates into one pull request, and keeps the `v` of fnox's release tags out of `mise.toml`, so
//! `tests/shell/fnox-github-app-token-guide.bats` still finds the same versions in both. The `renovate` Builtin stays
//! unchanged for consumers.
//!
//! It also turns on Renovate-based automerge (#716): every Renovate pull request is merged by Renovate itself once its
//! required checks pass, with `platformAutomerge` off because the repository does not allow GitHub's auto-merge. The npm
//! packages the `astro-site` builtin ships are the exception: a person merges those (#1031).

use std::sync::LazyLock;

use regex::Regex;
use scaffold_package_tests::pkg::{content, eval, read, root};
use scaffold_package_tests::presence::eval_config_with_renovate;
use serde_json::Value;

const RENOVATE: &str = ".github/renovate.json5";
const GUIDE: &str = "docs/guides/fnox-github-app-token.md";
const TOOLS: [&str; 2] = ["fnox", "age"];
const SITE_PACKAGES: &str = "pkl/Builtins/astro-site/assets/package.json";

static ROOT_CONTRACT: LazyLock<Value> =
    LazyLock::new(|| eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}")));

/// The rendered file as JSON: its header is `//` comment lines, which JSON5 allows, above plain JSON.
fn config(contract: &Value) -> Value {
    let text = content(contract, RENOVATE);
    let body: String = text
        .lines()
        .filter(|l| !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

fn custom_manager(config: &Value, tool: &str) -> Value {
    config["customManagers"]
        .as_array()
        .unwrap_or_else(|| panic!("no customManagers: {config}"))
        .iter()
        .find(|m| m["depNameTemplate"] == tool)
        .unwrap_or_else(|| panic!("no custom manager for {tool}: {config}"))
        .clone()
}

fn package_rules(config: &Value) -> Vec<Value> {
    config["packageRules"]
        .as_array()
        .unwrap_or_else(|| panic!("no packageRules: {config}"))
        .clone()
}

/// The version `mise.toml` pins for a tool, as Renovate's mise manager reads it.
fn mise_pin(tool: &str) -> String {
    let mise: toml::Table = read("mise.toml").parse().expect("mise.toml parses");
    mise["tools"][tool]
        .as_str()
        .unwrap_or_else(|| panic!("mise.toml pins {tool} as a plain string"))
        .to_owned()
}

#[test]
fn each_custom_manager_reads_the_version_mise_toml_pins_from_the_guide_header() {
    let config = config(&ROOT_CONTRACT);
    let guide = read(GUIDE);
    for tool in TOOLS {
        let manager = custom_manager(&config, tool);
        assert_eq!(manager["customType"], "regex", "{manager}");
        let pattern = manager["managerFilePatterns"][0]
            .as_str()
            .and_then(|p| p.strip_prefix('/'))
            .and_then(|p| p.strip_suffix('/'))
            .unwrap_or_else(|| panic!("a /regex/ file pattern: {manager}"));
        assert!(Regex::new(pattern).unwrap().is_match(GUIDE), "{pattern}");
        let matcher =
            Regex::new(manager["matchStrings"][0].as_str().expect("a match string")).unwrap();
        let found: Vec<&str> = matcher
            .captures_iter(&guide)
            .map(|c| {
                c.name("currentValue")
                    .expect("a currentValue group")
                    .as_str()
            })
            .collect();
        assert_eq!(found, [mise_pin(tool)], "{tool}: {matcher}");
    }
}

#[test]
fn each_tool_moves_in_one_pull_request_for_mise_toml_and_the_header() {
    let rules = package_rules(&config(&ROOT_CONTRACT));
    for tool in TOOLS {
        assert!(
            rules
                .iter()
                .any(|r| r["matchDepNames"] == serde_json::json!([tool]) && r["groupName"] == tool),
            "no group for {tool}: {rules:?}"
        );
    }
}

#[test]
fn fnox_versions_lose_the_v_of_the_release_tag_in_both_files() {
    let config = config(&ROOT_CONTRACT);
    let header = custom_manager(&config, "fnox")["extractVersionTemplate"].clone();
    let mise_rule = package_rules(&config)
        .into_iter()
        .find(|r| {
            r["matchManagers"] == serde_json::json!(["mise"])
                && r["matchDepNames"] == serde_json::json!(["fnox"])
        })
        .unwrap_or_else(|| panic!("no mise rule for fnox: {config}"));
    for extract in [header, mise_rule["extractVersion"].clone()] {
        let extract = Regex::new(extract.as_str().expect("an extractVersion")).unwrap();
        let version = extract.captures("v1.52.0").and_then(|c| c.name("version"));
        assert_eq!(version.map(|v| v.as_str()), Some("1.52.0"), "{extract}");
    }
}

#[test]
fn the_renovate_builtin_does_not_give_consumers_the_guide_rules() {
    let contract = eval_config_with_renovate(RENOVATE, "").unwrap_or_else(|e| panic!("{e}"));
    let config = config(&contract);
    assert!(config.get("customManagers").is_none(), "{config}");
    assert!(
        package_rules(&config)
            .iter()
            .all(|r| r.get("groupName") != Some(&Value::from("fnox"))),
        "{config}"
    );
}

/// The package rules for the npm files the `astro-site` builtin ships (#1031).
fn site_rules(config: &Value) -> Vec<Value> {
    package_rules(config)
        .into_iter()
        .filter(|r| r["matchFileNames"] == serde_json::json!([SITE_PACKAGES]))
        .collect()
}

#[test]
fn a_person_merges_every_update_of_the_site_packages() {
    assert!(root().join(SITE_PACKAGES).is_file(), "{SITE_PACKAGES}");
    let rules = site_rules(&config(&ROOT_CONTRACT));
    let everything: Vec<&Value> = rules
        .iter()
        .filter(|r| r.get("matchUpdateTypes").is_none())
        .collect();
    assert_eq!(everything.len(), 1, "{rules:?}");
    assert_eq!(everything[0]["automerge"], Value::Bool(false), "{rules:?}");
}

#[test]
fn the_site_packages_move_together_except_for_a_major_version() {
    let rules = site_rules(&config(&ROOT_CONTRACT));
    let grouped: Vec<&Value> = rules
        .iter()
        .filter(|r| r.get("groupName").is_some())
        .collect();
    assert_eq!(grouped.len(), 1, "{rules:?}");
    assert_eq!(
        grouped[0]["matchUpdateTypes"],
        serde_json::json!(["minor", "patch"]),
        "a major version is on its own: {rules:?}"
    );
}

#[test]
fn renovate_merges_its_own_pull_requests_once_the_checks_pass() {
    let config = config(&ROOT_CONTRACT);
    assert_eq!(config["automerge"], Value::Bool(true), "{config}");
    assert_eq!(config["platformAutomerge"], Value::Bool(false), "{config}");
    let held: Vec<Value> = package_rules(&config)
        .into_iter()
        .filter(|r| r.get("automerge") == Some(&Value::Bool(false)))
        .map(|r| r["matchFileNames"].clone())
        .collect();
    assert_eq!(
        held,
        [serde_json::json!([SITE_PACKAGES])],
        "only the site's packages wait for a person"
    );
}

#[test]
fn the_renovate_builtin_does_not_turn_on_automerge_for_consumers() {
    let contract = eval_config_with_renovate(RENOVATE, "").unwrap_or_else(|e| panic!("{e}"));
    let config = config(&contract);
    assert!(config.get("automerge").is_none(), "{config}");
    assert!(config.get("platformAutomerge").is_none(), "{config}");
}
