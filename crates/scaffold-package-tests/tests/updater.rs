//! `options.updater`: which dependency updater is rendered, Dependabot or Renovate. `auto` is Renovate when the runner reports a Renovate
//! configuration file in the repository, and Dependabot otherwise. The Renovate file is `.github/renovate.json5`, owned like `dependabot.yml`,
//! and it turns Renovate off for every file the package owns, so `upgrade` stays the only thing that moves the pins in them.

use scaffold_core::paths::WORKFLOWS_PREFIX;
use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, eval, paths, root};
use scaffold_package_tests::presence::{COMPOSITION, eval_config, eval_config_with_renovate};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const DEPENDABOT: &str = ".github/dependabot.yml";
const RENOVATE: &str = ".github/renovate.json5";

fn has(contract: &Value, path: &str) -> bool {
    paths(contract).iter().any(|p| p == path)
}

fn render(without: &[&str], extra: &str) -> Value {
    eval_config(without, extra, COMPOSITION, "").unwrap_or_else(|e| panic!("{e}"))
}

fn detecting(found: &str, extra: &str) -> Result<Value, String> {
    eval_config_with_renovate(found, extra)
}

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

/// The package rules that turn Renovate off (`enabled: false`).
fn disabled(contract: &Value) -> Vec<Value> {
    config(contract)["packageRules"]
        .as_array()
        .expect("packageRules")
        .iter()
        .filter(|r| r["enabled"] == false)
        .cloned()
        .collect()
}

fn disabled_files(contract: &Value) -> Vec<String> {
    disabled(contract)
        .iter()
        .flat_map(|r| r["matchFileNames"].as_array().cloned().unwrap_or_default())
        .map(|f| f.as_str().unwrap().to_owned())
        .collect()
}

fn disabled_packages(contract: &Value) -> Vec<String> {
    disabled(contract)
        .iter()
        .flat_map(|r| {
            r["matchPackageNames"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .map(|f| f.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_repository_with_no_renovate_file_gets_dependabot() {
    let c = detecting("", "").unwrap();
    assert!(has(&c, DEPENDABOT) && !has(&c, RENOVATE));
}

#[test]
fn auto_is_renovate_where_the_repository_has_the_renovate_file() {
    let c = detecting(RENOVATE, "").unwrap();
    assert!(has(&c, RENOVATE) && !has(&c, DEPENDABOT));
}

#[test]
fn updater_renovate_renders_renovate_where_the_repository_has_no_file_yet() {
    let c = detecting("", "updater = \"renovate\"").unwrap();
    assert!(has(&c, RENOVATE) && !has(&c, DEPENDABOT));
}

#[test]
fn updater_dependabot_is_dependabot_even_when_the_repository_has_a_renovate_file() {
    let c = detecting(RENOVATE, "updater = \"dependabot\"").unwrap();
    assert!(has(&c, DEPENDABOT) && !has(&c, RENOVATE));
}

#[test]
fn a_renovate_file_at_another_path_is_refused_with_the_way_out() {
    for extra in ["", "updater = \"renovate\""] {
        let e = detecting("renovate.json", extra).expect_err("refused");
        assert!(e.contains("renovate.json") && e.contains(RENOVATE), "{e}");
        assert!(e.contains("amendFile"), "{e}");
    }
}

#[test]
fn leaving_out_the_chosen_updater_renders_no_updater() {
    let c = render(&["renovate"], "updater = \"renovate\"");
    assert!(!has(&c, RENOVATE) && !has(&c, DEPENDABOT));
    let c = render(&["dependabot"], "updater = \"dependabot\"");
    assert!(!has(&c, RENOVATE) && !has(&c, DEPENDABOT));
}

#[test]
fn an_unknown_updater_is_refused() {
    let e = eval_config(&[], "updater = \"renovatebot\"", COMPOSITION, "").unwrap_err();
    assert!(e.contains("updater"), "{e}");
}

#[test]
fn renovate_is_off_for_every_workflow_the_package_renders() {
    let c = render(&[], "updater = \"renovate\"");
    let files = disabled_files(&c);
    let workflows: Vec<String> = paths(&c)
        .into_iter()
        .filter(|p| p.starts_with(WORKFLOWS_PREFIX) && p.ends_with(".yml"))
        .filter(|p| p != workflow_path!("release.yml"))
        .collect();
    assert!(!workflows.is_empty());
    for w in &workflows {
        assert!(files.contains(w), "{w} is not turned off: {files:?}");
    }
}

#[test]
fn renovate_is_off_for_the_owned_tool_pins() {
    let c = render(&[], "updater = \"renovate\"");
    let files = disabled_files(&c);
    assert!(files.contains(&".mise.toml".to_owned()), "{files:?}");
    assert!(
        files.contains(&"rust-toolchain.toml".to_owned()),
        "{files:?}"
    );
}

#[test]
fn renovate_is_off_for_test_fixtures_and_not_for_an_archive_folder() {
    let c = render(&[], "updater = \"renovate\"");
    let files = disabled_files(&c);
    for path in ["**/fixtures/**", "**/__fixtures__/**", "**/testdata/**"] {
        assert!(
            files.contains(&path.to_owned()),
            "{path} is not turned off: {files:?}"
        );
    }
    assert!(
        !files.contains(&"archive/**".to_owned()),
        "the package assumes no archive folder (ADR-0063): {files:?}"
    );
}

#[test]
fn this_repository_turns_renovate_off_for_its_own_test_crates_and_fixtures() {
    let c = eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}"));
    let files = disabled_files(&c);
    for path in [
        "crates/scaffold-features/**",
        "crates/scaffold-package-tests/**",
        "features/projects/**",
    ] {
        assert!(
            files.contains(&path.to_owned()),
            "{path} is not turned off: {files:?}"
        );
    }
}

#[test]
fn this_repository_turns_renovate_off_for_cargo_dev_dependencies() {
    let c = eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        disabled(&c).iter().any(|rule| {
            rule["matchManagers"] == serde_json::json!(["cargo"])
                && rule["matchDepTypes"] == serde_json::json!(["dev-dependencies"])
        }),
        "{:?}",
        disabled(&c)
    );
}

#[test]
fn the_dev_dependencies_exclusion_is_this_repository_only() {
    let c = render(&[], "updater = \"renovate\"");
    assert!(
        !disabled(&c)
            .iter()
            .any(|rule| rule.get("matchDepTypes").is_some())
    );
}

#[test]
fn renovate_keeps_the_dependabot_schedule_cooldown_and_groups() {
    let c = render(&[], "updater = \"renovate\"");
    let v = config(&c);
    assert_eq!(v["minimumReleaseAge"], "7 days");
    assert_eq!(v["prConcurrentLimit"], 5);
    assert_eq!(v["schedule"], serde_json::json!(["* 0-8 * * 1"]));
    assert_eq!(v["labels"], serde_json::json!(["dependencies"]));
    let rules = v["packageRules"].as_array().unwrap();
    let group = |name: &str| {
        rules
            .iter()
            .find(|r| r["groupName"] == name)
            .unwrap_or_else(|| panic!("no {name} group"))
            .clone()
    };
    assert_eq!(
        group("cargo-minor-patch")["matchUpdateTypes"],
        serde_json::json!(["minor", "patch"])
    );
    assert_eq!(
        group("actions-minor-patch")["matchManagers"],
        serde_json::json!(["github-actions"])
    );
    let actions = rules
        .iter()
        .find(|r| r["semanticCommitType"] == "ci")
        .expect("the actions commit type");
    assert_eq!(
        actions["matchManagers"],
        serde_json::json!(["github-actions"])
    );
}

#[test]
fn a_repository_that_is_not_rust_has_no_cargo_rule() {
    let dir = temp_dir();
    let path = dir.path().join("typescript.pkl");
    std::fs::write(
        &path,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{\n  runnerVersion = \"0.4.0\"\n  updater = \"renovate\"\n}}\nworkflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
            root = root().display()
        ),
    )
    .unwrap();
    let c = eval(&path).unwrap_or_else(|e| panic!("{e}"));
    let text = content(&c, RENOVATE);
    assert!(!text.contains("cargo"), "{text}");
}

#[test]
fn a_binary_repository_leaves_the_artifact_actions_to_dist() {
    let c = render(&[], "updater = \"renovate\"; binary = true");
    let packages = disabled_packages(&c);
    assert!(packages.contains(&"actions/upload-artifact".to_owned()));
    assert!(packages.contains(&"actions/download-artifact".to_owned()));
}

/// The rules that turn the runner updates off, as `dist generate` owns the runners of release.yml (#1076).
fn disabled_runner_rules(c: &Value) -> Vec<Value> {
    disabled(c)
        .into_iter()
        .filter(|r| r["matchDatasources"] == serde_json::json!(["github-runners"]))
        .collect()
}

#[test]
fn a_binary_repository_leaves_the_runners_of_release_yml_to_dist() {
    // dist writes release.yml for every binary repository, whatever `releaseShape` says about who publishes.
    for extra in [
        "updater = \"renovate\"; binary = true",
        "updater = \"renovate\"; binary = true; releaseShape = \"published\"",
    ] {
        let rules = disabled_runner_rules(&render(&[], extra));
        assert_eq!(rules.len(), 1, "{extra}: {rules:?}");
        // Only that file: the repository's own workflows keep their runner updates.
        assert_eq!(
            rules[0]["matchFileNames"],
            serde_json::json!([".github/workflows/release.yml"])
        );
    }
}

#[test]
fn a_release_yml_the_repository_writes_keeps_its_runner_updates() {
    for extra in [
        "updater = \"renovate\"; binary = false",
        "updater = \"renovate\"; binary = false; releaseShape = \"draft\"",
    ] {
        let c = render(&[], extra);
        assert!(disabled_runner_rules(&c).is_empty(), "{extra}");
    }
}

#[test]
fn the_git_dependencies_dependabot_ignores_are_ignored_too() {
    let c = render(
        &[],
        "updater = \"renovate\"; gitDependencyIgnore { \"pahdk-core\" }",
    );
    assert!(disabled_packages(&c).contains(&"pahdk-core".to_owned()));
}

#[test]
fn dependabot_github_actions_off_turns_the_actions_manager_off() {
    let c = render(
        &[],
        "updater = \"renovate\"; dependabotGithubActions = \"off\"",
    );
    assert!(disabled(&c).iter().any(|r| r["matchManagers"]
        == serde_json::json!(["github-actions"])
        && r.get("matchFileNames").is_none()));
}

#[test]
fn the_rust_toolchain_is_left_to_the_toolchain_check() {
    let c = render(&[], "updater = \"renovate\"");
    assert!(
        disabled(&c)
            .iter()
            .any(|r| r["matchDepNames"] == serde_json::json!(["rust"]))
    );
}

/// A repository's own `rust-version` (MSRV) entry is a custom manager that also names its dependency `rust`.
#[test]
fn the_toolchain_rule_leaves_a_repository_custom_manager_alone() {
    let c = render(&[], "updater = \"renovate\"");
    let rule = disabled(&c)
        .into_iter()
        .find(|r| r["matchDepNames"] == serde_json::json!(["rust"]))
        .expect("the toolchain rule is rendered");
    assert_eq!(
        rule["matchManagers"],
        serde_json::json!(["!custom.jsonata", "!custom.regex"])
    );
}

#[test]
fn the_file_ends_with_a_newline_and_says_how_to_change_it() {
    let c = render(&[], "updater = \"renovate\"");
    let text = content(&c, RENOVATE);
    assert!(text.ends_with("}\n"), "{text}");
    assert!(text.contains("Presets.amendFile"), "{text}");
}

#[test]
fn renovate_runs_in_full_mode_so_a_silent_hosted_app_delivers() {
    let c = render(&[], "updater = \"renovate\"");
    assert_eq!(config(&c)["mode"], "full");
}

#[test]
fn the_dependency_dashboard_is_pinned_and_labelled_by_default() {
    let c = render(&[], "updater = \"renovate\"");
    let v = config(&c);
    assert_eq!(
        v["dependencyDashboard"],
        serde_json::json!({ "pinned": true, "labels": ["dependencies"] })
    );
    assert!(v.get("dependencyDashboardApproval").is_none(), "{v}");
}

#[test]
fn turning_the_dependency_dashboard_off_disables_it_and_keeps_full_mode() {
    let c = render(&[], "updater = \"renovate\"\n  dependencyDashboard = false");
    let v = config(&c);
    assert_eq!(
        v["dependencyDashboard"],
        serde_json::json!({ "enabled": false })
    );
    assert_eq!(v["mode"], "full");
    assert!(v.get("dependencyDashboardApproval").is_none(), "{v}");
}

#[test]
fn the_dependency_dashboard_option_on_without_renovate_is_refused() {
    let e = detecting("", "dependencyDashboard = true").expect_err("auto resolves to dependabot");
    assert!(
        e.contains("dependencyDashboard") && e.contains("updater"),
        "{e}"
    );
    let e = eval_config(
        &[],
        "updater = \"dependabot\"\n  dependencyDashboard = true",
        COMPOSITION,
        "",
    )
    .expect_err("dependabot");
    assert!(
        e.contains("dependencyDashboard") && e.contains("updater"),
        "{e}"
    );
    let e = eval_config(
        &["renovate"],
        "updater = \"renovate\"\n  dependencyDashboard = true",
        COMPOSITION,
        "",
    )
    .expect_err("renovate left out");
    assert!(
        e.contains("dependencyDashboard") && e.contains("without"),
        "{e}"
    );
}

#[test]
fn leaving_the_dependency_dashboard_option_unset_never_refuses() {
    assert!(detecting("", "").is_ok());
    render(&["renovate"], "updater = \"renovate\"");
    render(
        &[],
        "updater = \"dependabot\"\n  dependencyDashboard = false",
    );
}

#[test]
fn this_repository_has_one_mode_key_and_the_pinned_dashboard() {
    let c = eval(&root().join(".scaffold.pkl")).unwrap_or_else(|e| panic!("{e}"));
    let text = content(&c, RENOVATE);
    assert_eq!(text.matches("\"mode\"").count(), 1, "{text}");
    let v = config(&c);
    assert_eq!(v["mode"], "full");
    assert_eq!(v["dependencyDashboard"]["pinned"], true);
}
