//! Ported from `runner/test/templates.test.ts`: the assets the builtins ship are templates, the converted configs are
//! generated as `content` in Pkl, and no builtin patches rendered text.

use regex::Regex;
use scaffold_package_tests::pkg::{raw_eval, root};
use scaffold_package_tests::repo::temp_dir;
use std::path::PathBuf;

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
        // npm and mise read these, and Renovate updates them, only under their own names (ADR-0087, ADR-0090). mise also checks its
        // graph against the digest in its lock. They are copied, never rendered.
        .filter(|a| !(a.builtin == "aislop" && a.file.starts_with("package")))
        .filter(|a| {
            !(a.builtin == "ctxharness"
                && (a.file.starts_with("mise.") || a.file.starts_with(".mise/")))
        })
        .map(|a| format!("{}/{}", a.builtin, a.file))
        .collect();
    assert_eq!(plain, Vec::<String>::new());
    assert!(!assets().is_empty(), "the builtins ship assets");
}

/// The configs converted from Jinja templates to Pkl code carry `content` and neither `template` nor `context`, read from the raw
/// contract before the runner renders any template.
#[test]
fn the_converted_configs_are_content_with_no_template_or_context() {
    let dir = temp_dir();
    let config = dir.path().join("scaffold.pkl");
    let r = root();
    std::fs::write(
        &config,
        format!(
            "amends \"file://{r}/pkl/Config.pkl\"\nimport \"file://{r}/pkl/Builtins.pkl\"\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; binary = true; skills = true; reviewBot = \"coderabbit\"; compositeAction = true; runnerVersion = \"0.1.9\"; crateName = \"demo\"; skillName = \"demo-skill\" }}\nfiles {{\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n  ...Builtins.standardFiles(options)\n  ...Builtins.hkFiles(options)\n  ...Builtins.miseFiles(options)\n}}\n",
            r = r.display()
        ),
    )
    .unwrap();
    let contract = raw_eval(&config).unwrap_or_else(|e| panic!("{e}"));
    let files = contract["files"].as_array().expect("a contract has files");
    for path in [
        "rust-toolchain.toml",
        ".rumdl.toml",
        "dist-workspace.toml",
        ".github/betterleaks.toml",
        ".github/actionlint.yaml",
        ".coderabbit.yaml",
        ".github/ctxharness.yml",
        ".github/plumber.yaml",
        ".github/zizmor.yml",
        ".claude/settings.json",
        ".github/ISSUE_TEMPLATE/config.yml",
        ".github/ISSUE_TEMPLATE/bug_report.yml",
        ".github/ISSUE_TEMPLATE/enhancement.yml",
        ".github/ISSUE_TEMPLATE/spike.yml",
        ".github/ISSUE_TEMPLATE/documentation.yml",
        ".github/ISSUE_TEMPLATE/question.yml",
        ".github/hk.shared.pkl",
        "hk.pkl",
        "mise.toml",
        ".mise.toml",
        ".agnix.toml",
        ".github/deny.toml",
    ] {
        let file = files
            .iter()
            .find(|f| f["path"] == path)
            .unwrap_or_else(|| panic!("no file {path}"));
        assert!(file["content"].is_string(), "{path} has content");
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
