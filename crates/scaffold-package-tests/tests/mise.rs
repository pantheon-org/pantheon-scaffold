//! Ported from `runner/test/mise.test.ts`: the mise files the package renders, and real mise reading them. The owned `.mise.toml` holds the
//! scaffold pins, settings, env and hooks; `mise.toml` is seeded once for the repository's own tools and tasks. The last test needs `mise` on
//! the PATH.

use regex::Regex;
use scaffold_core::lockcheck::{SUPPORTED_PLATFORMS, WINDOWS_PLATFORM};
use scaffold_core::pins::{MISE_CONFIG, NewPins, RUNNER_TOOL, write_pins};
use scaffold_package_tests::pkg::{content, eval, file, fixture, mode, render};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;
use std::process::Command;
use std::sync::LazyLock;

static CONTRACT: LazyLock<Value> = LazyLock::new(|| render("mise"));

#[test]
fn the_mise_files_are_the_owned_pins_the_seeded_repo_config_and_the_external_lock() {
    let mut classes: Vec<String> = CONTRACT["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            format!(
                "{}:{}",
                f["class"].as_str().unwrap(),
                f["path"].as_str().unwrap()
            )
        })
        .collect();
    classes.sort();
    assert_eq!(
        classes,
        ["external:mise.lock", "owned:.mise.toml", "seed:mise.toml"]
    );
    assert!(file(&CONTRACT, "mise.lock").get("content").is_none());
    for f in CONTRACT["files"].as_array().unwrap() {
        let path = f["path"].as_str().unwrap();
        assert_eq!(mode(&CONTRACT, path), "0644", "{path}");
    }
}

#[test]
fn the_owned_file_pins_the_shared_tools_and_holds_the_lockfile_policy_the_env_and_the_hooks() {
    let text = content(&CONTRACT, ".mise.toml");
    for pin in [
        "actionlint = \"1.7.12\"",
        "zizmor = \"1.32.0\"",
        "rumdl = \"0.3.10\"",
        "\"github:agent-sh/agnix\" = \"0.56.6\"",
        "hk = { version = \"latest\", lazy = true }",
        "pkl = \"latest\"",
        "yq = \"latest\"",
        "jq = \"latest\"",
        "shellcheck = \"latest\"",
        "\"github:pantheon-org/pantheon-scaffold\" =",
        "minimum_release_age = \"7d\"",
        "lockfile = true",
        "locked_verify_provenance = true",
    ] {
        assert!(text.contains(pin), "{pin}");
    }
    for line in [
        "HK_MISE = \"1\"",
        "postinstall = \"if command -v hk >/dev/null; then hk install; fi\"",
        "enter = \"mise install -q\"",
    ] {
        assert!(text.contains(line), "{line}");
    }
}

#[test]
fn the_seeded_repo_file_holds_the_tasks_and_no_scaffold_pin_or_policy() {
    let text = content(&CONTRACT, "mise.toml");
    assert!(text.contains("Seeded once"));
    for task in [
        "[tasks.setup]",
        "[tasks.lint]",
        "[tasks.lint-fix]",
        "[tasks.fmt]",
        "[tasks.check]",
    ] {
        assert!(text.contains(task), "{task}");
    }
    for absent in [
        "\"github:pantheon-org/pantheon-scaffold\" =",
        "lockfile = true",
        "minimum_release_age",
        "HK_MISE",
        "postinstall",
        "actionlint =",
    ] {
        assert!(!text.contains(absent), "{absent}");
    }
}

fn lockfile_platforms(mise_toml: &str) -> Vec<String> {
    let line = Regex::new(r"lockfile_platforms = \[(.*)\]").unwrap();
    line.captures(mise_toml).expect("a lockfile_platforms line")[1]
        .split(',')
        .map(|s| s.trim().replace('"', ""))
        .collect()
}

#[test]
fn lockfile_platforms_is_the_platforms_the_runner_is_built_for_and_leaves_windows_to_the_opt_in() {
    let supported: Vec<&str> = SUPPORTED_PLATFORMS
        .iter()
        .map(|(platform, _)| *platform)
        .filter(|platform| *platform != WINDOWS_PLATFORM)
        .collect();
    assert_eq!(
        lockfile_platforms(content(&CONTRACT, ".mise.toml")),
        supported
    );
}

#[test]
fn the_windows_option_adds_windows_x64_to_the_locked_platforms_and_nothing_else_moves() {
    let holder = temp_dir();
    let config = holder.path().join("scaffold.pkl");
    let source = |windows: &str| {
        format!(
            "amends \"{root}/pkl/Config.pkl\"\n\nimport \"{root}/pkl/Builtins.pkl\"\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.1.2\"; {windows} }}\n\nfiles {{\n  ...Builtins.miseFiles(options)\n}}\n",
            root = scaffold_package_tests::pkg::root().display()
        )
    };
    std::fs::write(&config, source("windows = true")).unwrap();
    let on = eval(&config).expect("renders with windows on");
    std::fs::write(&config, source("windows = false")).unwrap();
    let off = eval(&config).expect("renders with windows off");
    let mise = |contract: &Value| content(contract, ".mise.toml").to_owned();
    assert_eq!(
        lockfile_platforms(&mise(&on)),
        ["linux-x64", "linux-arm64", "macos-arm64", "windows-x64"]
    );
    // Off is today's render, byte for byte, and the opt-in changes only the platform line.
    assert_eq!(mise(&off), content(&CONTRACT, ".mise.toml"));
    assert_eq!(mise(&on).replace(", \"windows-x64\"", ""), mise(&off));
}

#[test]
fn the_toolchain_option_reaches_the_rust_entry() {
    assert!(
        content(&CONTRACT, ".mise.toml")
            .contains("rust = { version = \"1.96.1\", components = \"rustfmt,clippy\" }")
    );
}

#[test]
fn using_the_mise_builtin_without_a_runner_version_and_not_as_a_released_package_fails_with_a_clear_message()
 {
    let error = eval(&fixture("mise-no-runner")).expect_err("the render is refused");
    assert!(error.contains("runnerVersion"), "{error}");
}

/// #1093: the package goes by `runnerVersion` before its own version, so the pins `upgrade` writes have to include it.
#[test]
fn a_config_that_set_the_old_runner_version_renders_the_new_one_after_its_pins_move() {
    let holder = temp_dir();
    let dir = holder.path();
    let config = dir.join("scaffold.pkl");
    let released = |v: &str, sum: &str| {
        format!(
            "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{v}/pantheon-scaffold@{v}::sha256:{sum}#"
        )
    };
    let (old, new) = ("a".repeat(64), "c".repeat(64));
    let package = released("0.6.1", &old);
    std::fs::write(
        &config,
        format!(
            "amends \"{package}/Config.pkl\"\nimport \"{package}/Builtins.pkl\"\noptions {{\n  runnerVersion = \"0.6.1\"\n}}\nfiles {{ ...Builtins.miseFiles(options) }}\n"
        ),
    )
    .unwrap();
    let pin = |v: &str| format!("\"{RUNNER_TOOL}\" = \"{v}\"");
    std::fs::write(
        dir.join(MISE_CONFIG),
        format!("[tools]\n{}\n", pin("0.6.1")),
    )
    .unwrap();
    let next = NewPins {
        version: "0.13.3",
        checksum: &new,
    };
    write_pins(dir, "scaffold.pkl", &next).unwrap();

    // The release is made up, so the package of this checkout stands in for it.
    let moved = std::fs::read_to_string(&config).unwrap();
    let here = scaffold_package_tests::pkg::root().join("pkl");
    std::fs::write(
        &config,
        moved.replace(&released("0.13.3", &new), &here.display().to_string()),
    )
    .unwrap();
    let contract = eval(&config).expect("renders");
    let rendered = content(&contract, MISE_CONFIG);
    assert!(rendered.contains(&pin("0.13.3")), "{rendered}");
    assert!(!rendered.contains("0.6.1"), "{rendered}");
}

/// Decision 29 with the real mise: the repository's `mise.toml` adds its own tool, and the owned `.mise.toml` wins a conflict. The data
/// directory is empty and only the tools the config asks for are listed (`--current`), so the result does not depend on what is installed.
#[test]
fn real_mise_reads_both_files_and_lets_the_owned_pins_win_a_conflict() {
    let holder = temp_dir();
    let dir = holder.path();
    std::fs::create_dir(dir.join("data")).unwrap();
    let empty = dir.join("empty.toml");
    std::fs::write(&empty, "").unwrap();
    // The owned pins win the `jq` conflict; `tokei` is the repository's own.
    std::fs::write(
        dir.join(".mise.toml"),
        "[tools]\njq = \"1.8.2\"\n[settings]\nlockfile_platforms = [\"linux-x64\"]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("mise.toml"),
        "[tools]\njq = \"1.6\"\ntokei = \"13.0.0\"\n",
    )
    .unwrap();
    // MISE_DISABLE_TOOLS is cleared because the workflows set it to skip Rust in the locked install, and this test needs the full list.
    let output = Command::new("mise")
        .args(["ls", "--current", "--json"])
        .current_dir(dir)
        .env("MISE_DISABLE_TOOLS", "")
        .env("MISE_DATA_DIR", dir.join("data"))
        .env("MISE_CEILING_PATHS", dir.parent().unwrap())
        .env("MISE_TRUSTED_CONFIG_PATHS", dir)
        .env("MISE_GLOBAL_CONFIG_FILE", &empty)
        .env("MISE_SYSTEM_CONFIG_FILE", &empty)
        .output()
        .expect("mise runs: is it on the PATH?");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tools: Value = serde_json::from_slice(&output.stdout).expect("mise prints JSON");
    let tools = tools.as_object().unwrap();
    let requested = |name: &str| {
        tools[name][0]["requested_version"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let source = |name: &str| -> String {
        let path = tools[name][0]["source"]["path"].as_str().unwrap();
        if path.ends_with("/.mise.toml") {
            ".mise.toml".to_owned()
        } else if path.ends_with("/mise.toml") {
            "mise.toml".to_owned()
        } else {
            path.to_owned()
        }
    };
    assert_eq!(
        (requested("jq"), source("jq")),
        ("1.8.2".to_owned(), ".mise.toml".to_owned())
    );
    assert_eq!(
        (requested("tokei"), source("tokei")),
        ("13.0.0".to_owned(), "mise.toml".to_owned())
    );
    assert_eq!(tools.len(), 2);
}
