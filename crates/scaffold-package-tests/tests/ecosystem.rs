//! `options.ecosystem`: which language a repository is written in. `typescript` is the default and leaves the Rust builtins, the
//! toolchain and the cargo entry of dependabot.yml out; `python` and `go` reserve the value and render the same set for now; `rust` is
//! the opt-in that renders the Rust builtins and needs a toolchain. The Rust-only options (`toolchain`, `binary`) are refused outside it.

use scaffold_core::workflow_path;
use std::path::PathBuf;

use regex::Regex;
use scaffold_package_tests::pkg::{content, file, paths, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

fn config(options: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = temp_dir();
    let path = dir.path().join("ecosystem.pkl");
    std::fs::write(
        &path,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{\n  runnerVersion = \"0.4.0\"\n  {options}\n}}\nworkflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n  ...Builtins.miseFiles(options)\n  ...Builtins.hkFiles(options)\n}}\n",
            root = root().display()
        ),
    )
    .unwrap();
    (dir, path)
}

fn render(options: &str) -> Result<Value, String> {
    let (_keep, path) = config(options);
    scaffold_package_tests::pkg::eval(&path)
}

fn has(paths: &[String], path: &str) -> bool {
    paths.iter().any(|p| p == path)
}

fn rust_files(paths: &[String]) -> Vec<&String> {
    paths
        .iter()
        .filter(|p| {
            p.ends_with("rust-toolchain.toml")
                || p.contains("rust-ci")
                || p.contains("cargo-deny")
                || p.ends_with(".github/deny.toml")
                || p.ends_with("check-toolchain-version.sh")
        })
        .collect()
}

#[test]
fn the_default_is_typescript_and_it_renders_no_rust_no_toolchain_and_no_dependabot() {
    let typescript = render("ecosystem = \"typescript\"").expect("typescript renders");
    assert_eq!(render("").expect("the default renders"), typescript);

    let files = paths(&typescript);
    assert!(rust_files(&files).is_empty(), "{:?}", rust_files(&files));
    assert!(!has(&files, ".github/dependabot.yml"), "{files:?}");
    assert!(!has(&files, "dist-workspace.toml"), "{files:?}");
    assert!(
        !has(&files, workflow_path!("ci-audit-skill.yml")),
        "{files:?}"
    );
    let mise = content(&typescript, ".mise.toml");
    assert!(!mise.contains("rust ="), "{mise}");
    assert!(!mise.contains("1.96.1"), "{mise}");
    let gitignore = content(&typescript, ".gitignore");
    assert!(gitignore.contains("node_modules/"), "{gitignore}");
    assert!(!gitignore.contains("target/"), "{gitignore}");
    assert!(gitignore.contains(".pkl-gen/cache/"), "{gitignore}");
}

#[test]
fn python_and_go_reserve_the_value_and_render_the_same_set_as_typescript_for_now() {
    let typescript = render("ecosystem = \"typescript\"").expect("typescript renders");
    let without_gitignore = |contract: &Value| {
        let mut files = contract["files"].as_array().unwrap().clone();
        // .gitignore and the no-cache-files script hold the ecosystem's folders; no_cache_files.rs checks the script's list.
        files.retain(|f| {
            f["path"] != ".gitignore" && f["path"] != ".github/scripts/check-no-cache-files.sh"
        });
        files
    };
    for ecosystem in ["python", "go"] {
        let contract = render(&format!("ecosystem = \"{ecosystem}\""))
            .unwrap_or_else(|e| panic!("{ecosystem}: {e}"));
        assert_eq!(
            without_gitignore(&contract),
            without_gitignore(&typescript),
            "{ecosystem}"
        );
    }
    let python = render("ecosystem = \"python\"").unwrap();
    assert!(content(&python, ".gitignore").contains("__pycache__/"));
    let go = render("ecosystem = \"go\"").unwrap();
    assert!(content(&go, ".gitignore").contains("dist/"));
    // #310: the cache of rumdl, which the package installs in every ecosystem.
    for contract in [&typescript, &python, &go] {
        assert!(content(contract, ".gitignore").contains("\n.rumdl_cache/\n"));
    }
    assert!(!content(&go, ".gitignore").contains("target/"));
}

#[test]
fn rust_needs_a_toolchain_and_the_error_names_the_option_and_the_way_out() {
    let error = render("ecosystem = \"rust\"").expect_err("no toolchain");
    assert!(
        error.contains("options.toolchain is required while a Rust Builtin is present"),
        "{error}"
    );
    assert!(error.contains("ecosystem = \"rust\""), "{error}");
}

#[test]
fn a_repository_that_is_not_rust_refuses_a_toolchain_and_a_binary() {
    let error = render("ecosystem = \"typescript\"; toolchain = \"1.96.1\"")
        .expect_err("a toolchain outside Rust");
    assert!(
        error.contains("options.toolchain is set but options.ecosystem is \"typescript\""),
        "{error}"
    );
    let error = render("ecosystem = \"typescript\"; binary = true; crateName = \"demo\"")
        .expect_err("a binary outside Rust");
    assert!(
        error.contains("options.binary = true needs options.ecosystem = \"rust\""),
        "{error}"
    );
}

#[test]
fn the_rust_ecosystem_renders_the_rust_set_and_defaults_binary_and_skills_on() {
    let contract = render(
        "ecosystem = \"rust\"; toolchain = \"1.96.1\"; skillName = \"demo-skill\"; crateName = \"demo\"",
    )
    .expect("rust renders");
    let files = paths(&contract);
    for path in [
        "rust-toolchain.toml",
        workflow_path!("ci-testing.yml"),
        workflow_path!("scan-cargo-deny.yml"),
        ".github/deny.toml",
        workflow_path!("ci-audit-skill.yml"),
        "dist-workspace.toml",
        ".github/dependabot.yml",
    ] {
        assert!(has(&files, path), "{path} is missing from {files:?}");
    }
    let dependabot = content(&contract, ".github/dependabot.yml");
    assert!(
        dependabot.contains("package-ecosystem: cargo"),
        "{dependabot}"
    );
    assert!(
        dependabot.contains("package-ecosystem: github-actions"),
        "{dependabot}"
    );
}

#[test]
fn a_repository_that_is_not_rust_can_opt_into_a_skill_but_not_a_binary() {
    let contract = render("ecosystem = \"typescript\"; skills = true; skillName = \"demo-skill\"")
        .expect("a skill outside Rust");
    let files = paths(&contract);
    assert!(
        has(&files, workflow_path!("ci-audit-skill.yml")),
        "{files:?}"
    );
    assert!(!has(&files, "dist-workspace.toml"), "{files:?}");
}

#[test]
fn without_and_the_ecosystem_agree_about_the_rust_builtins() {
    // Listing a builtin the ecosystem already leaves out is allowed, and the requirements of the Rust builtins are not raised.
    let contract = render(
        "ecosystem = \"typescript\"; without { \"rust-toolchain\" }; dependabotGithubActions = \"on\"",
    )
    .expect("a redundant left-out builtin");
    let files = paths(&contract);
    assert!(rust_files(&files).is_empty(), "{:?}", rust_files(&files));
    assert!(!content(&contract, ".github/dependabot.yml").contains("package-ecosystem: cargo"));

    // A Rust repository can leave the three builtins out explicitly, and then needs no toolchain.
    let contract = render(
        "ecosystem = \"rust\"; binary = false; skills = false; without { \"rust-ci\"; \"rust-toolchain\"; \"cargo-deny\" }; dependabotGithubActions = \"on\"",
    )
    .expect("the Rust builtins are left out");
    let files = paths(&contract);
    assert!(rust_files(&files).is_empty(), "{:?}", rust_files(&files));
    let dependabot = content(&contract, ".github/dependabot.yml");
    assert!(
        !dependabot.contains("package-ecosystem: cargo"),
        "{dependabot}"
    );
    assert!(
        dependabot.contains("package-ecosystem: github-actions"),
        "{dependabot}"
    );
}

#[test]
fn a_repository_that_is_not_rust_gets_no_rust_wording_anywhere() {
    let rust_wording =
        Regex::new(r"(?i)\b(rust|cargo)\b|pahdk|target/|crates/|deny\.toml|rustup").unwrap();
    for ecosystem in ["typescript", "python", "go"] {
        for review in ["pr-agent", "coderabbit"] {
            let options = format!("ecosystem = \"{ecosystem}\"; reviewBot = \"{review}\"");
            let contract = render(&options).unwrap_or_else(|e| panic!("{options}: {e}"));
            for entry in contract["files"].as_array().unwrap() {
                let path = entry["path"].as_str().unwrap();
                assert!(
                    !rust_wording.is_match(path),
                    "{path} is a Rust file in {options}"
                );
                let body = entry["content"].as_str().unwrap_or("");
                // The shared changed-path classifier is deliberately language-neutral: its category list names every
                // ecosystem the package supports, so a non-Rust repository still gets the same one script.
                if path == ".github/scripts/changed-paths.sh" {
                    continue;
                }
                if (path.ends_with(".yml") || path.ends_with(".yaml")) && !body.is_empty() {
                    scaffold_package_tests::parse_yaml(body)
                        .unwrap_or_else(|e| panic!("{path} in {options}: {e}"));
                }
                for (line, text) in body.lines().enumerate() {
                    assert!(
                        !rust_wording.is_match(text),
                        "{path}:{} in {options}: {text}",
                        line + 1
                    );
                }
            }
        }
    }
}

#[test]
fn a_typescript_repository_with_its_own_workflows_still_gets_an_actions_only_dependabot_file() {
    let contract = render("ecosystem = \"typescript\"; dependabotGithubActions = \"on\"")
        .expect("typescript renders");
    let dependabot = content(&contract, ".github/dependabot.yml");
    assert!(
        !dependabot.contains("package-ecosystem: cargo"),
        "{dependabot}"
    );
    assert!(
        dependabot.contains("package-ecosystem: github-actions"),
        "{dependabot}"
    );
    assert!(
        dependabot.contains("There is no cargo entry"),
        "{dependabot}"
    );
    assert!(!dependabot.contains("Cargo dependencies"), "{dependabot}");
    assert!(!dependabot.contains("Cargo caveat"), "{dependabot}");
    // The entry still excludes the workflow files the package owns, and only those.
    let excluded = file(&contract, ".github/dependabot.yml")["content"]
        .as_str()
        .unwrap()
        .lines()
        .filter(|l| l.trim_start().starts_with("- .github/workflows/"))
        .count();
    assert!(excluded > 5, "{dependabot}");
}

/// #705: every ecosystem ignores local secrets files (`.env`, and the `.env.keys` that dotenvx writes), local override
/// files (`*.local`) and hk's local override of `hk.pkl` (`hk.local.pkl`, which `*.local` does not match). Each is
/// checked as a whole line, so `.env.keys` alone does not satisfy `.env`.
#[test]
fn every_ecosystem_ignores_local_secrets_and_local_override_files() {
    let rust = "ecosystem = \"rust\"; toolchain = \"1.96.1\"; skills = false; binary = false";
    for options in [
        rust,
        "ecosystem = \"typescript\"",
        "ecosystem = \"python\"",
        "ecosystem = \"go\"",
    ] {
        let contract = render(options).unwrap_or_else(|e| panic!("{options}: {e}"));
        let lines: Vec<&str> = content(&contract, ".gitignore").lines().collect();
        for wanted in [".env", ".env.keys", "*.local", "hk.local.pkl"] {
            assert!(lines.contains(&wanted), "{options}: {wanted} in {lines:?}");
        }
    }
}
