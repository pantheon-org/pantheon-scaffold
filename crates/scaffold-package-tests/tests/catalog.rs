//! The list behind `pantheon-scaffold builtins` (`pkl/Catalog.pkl`, #1106): every Builtin of the package has a line, the ones a config
//! renders are on, and each one that is off says how to switch it on or why it cannot be.

use std::collections::{BTreeMap, BTreeSet};

use scaffold_core::catalog::{Builtin, Catalog, parse};
use scaffold_core::pkl::{EvalOptions, eval_expression_json};
use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;

/// What `init` writes, with the upgrade workflow a config adds itself.
const COMPOSITION: &str = "workflows {\n  ...Builtins.standardWorkflows(options)\n  [\"upgrade-scaffold\"] = Builtins.upgradeWorkflow(options)\n}\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n  ...Builtins.miseFiles(options)\n  ...Builtins.hkFiles(options)\n}";
const RUST: &str =
    "ecosystem = \"rust\"; toolchain = \"1.96.1\"; crateName = \"c\"; skillName = \"s\"";

/// The catalog of a config, and the Builtins its files name.
fn read(options: &str, composition: &str) -> (Catalog, BTreeSet<String>) {
    let dir = temp_dir();
    let config = dir.path().join("catalog.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{ runnerVersion = \"0.1.9\"; {options} }}\n{composition}\n",
            root = root().display()
        ),
    )
    .unwrap();
    let value = eval_expression_json(
        &config,
        dir.path(),
        &EvalOptions {
            allow_files_under: vec![root().join("pkl")],
            ..EvalOptions::default()
        },
        "new JsonRenderer {}.renderValue(catalog)",
    )
    .unwrap_or_else(|e| panic!("{options}: {e}"));
    let contract = eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"));
    let rendered = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        // The script every path policy shares names each Builtin that can have one, whether or not its option is on.
        .filter(|f| f["path"] != ".github/scripts/changed-paths.sh")
        .flat_map(|f| f["builtins"].as_array().cloned().unwrap_or_default())
        .map(|b| b.as_str().unwrap().to_owned())
        .collect();
    (parse(value).unwrap(), rendered)
}

fn by_name(catalog: &Catalog) -> BTreeMap<&str, &Builtin> {
    catalog.builtins.iter().map(|b| (&*b.name, b)).collect()
}

fn how(catalog: &Catalog, name: &str) -> Option<String> {
    by_name(catalog)[name].switch_on.clone()
}

#[test]
fn every_builtin_folder_has_a_line_in_name_order() {
    let mut folders: Vec<String> = std::fs::read_dir(root().join("pkl/Builtins"))
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    folders.sort();
    let (catalog, _) = read("", COMPOSITION);
    let listed: Vec<&str> = catalog.builtins.iter().map(|b| &*b.name).collect();
    assert_eq!(listed, folders);
    for builtin in &catalog.builtins {
        assert!(
            !builtin.summary.ends_with('.') && builtin.summary.len() <= 120,
            "{}: one line with no full stop: {}",
            builtin.name,
            builtin.summary
        );
    }
}

#[test]
fn a_builtin_is_on_exactly_when_the_config_renders_it_and_says_how_when_it_is_not() {
    // A pin and a hook step in the files of mise and hk, with no file of their own.
    let no_file = ["actionlint", "biome", "markdownlint"];
    for options in [
        "",
        RUST,
        "ecosystem = \"python\"",
        "biome = true; markdownlint = true; reviewBot = \"coderabbit\"; updater = \"renovate\"; codeql = true; bdd = true; scaffoldFirst = true; astroSite = new AstroSite {}",
        "without { \"zizmor\"; \"aislop\"; \"hk\"; \"pr-agent\" }; checksSummary = false; actionsLock = true; shellScripts = true; conflictMarkers = true",
    ] {
        let (catalog, rendered) = read(options, COMPOSITION);
        for builtin in &catalog.builtins {
            let name = &*builtin.name;
            if rendered.contains(name) {
                assert!(builtin.on, "{options}: {name} renders a file");
            }
            if builtin.on {
                assert!(
                    rendered.contains(name) || no_file.contains(&name),
                    "{options}: {name} renders nothing"
                );
                assert_eq!(
                    (&builtin.switch_on, &builtin.note),
                    (&None, &None),
                    "{name}"
                );
            } else {
                assert_ne!(
                    builtin.switch_on.is_some(),
                    builtin.note.is_some(),
                    "{options}: {name} says how to switch it on, or why it cannot be"
                );
            }
        }
    }
}

#[test]
fn the_option_it_names_switches_the_builtin_on() {
    let (rust, _) = read(RUST, COMPOSITION);
    let (typescript, _) = read("", COMPOSITION);
    // A placeholder in angle brackets is the repository's to fill in, and these two need a second option beside theirs.
    let filled = |how: &str| {
        how.replace("<provider>/<model>", "opencode/some-model")
            .replace("<task>", "test")
            .replace("<path>", "version.txt")
    };
    let needs = BTreeMap::from([
        ("release-bump", "releaseShape = \"draft\"; binary = false"),
        ("audit-skill", "skillName = \"s\""),
    ]);
    for (base, catalog) in [(RUST, rust), ("", typescript)] {
        let mut set = 0;
        for builtin in catalog.builtins.iter().filter(|b| !b.on) {
            let name = &*builtin.name;
            let Some(option) = builtin
                .switch_on
                .as_deref()
                .and_then(|h| h.strip_prefix("set `"))
                .and_then(|h| h.strip_suffix("` in options"))
            else {
                continue;
            };
            let extra = needs.get(name).copied().unwrap_or("");
            let (after, _) = read(&format!("{base}; {}; {extra}", filled(option)), COMPOSITION);
            assert!(by_name(&after)[name].on, "{base}: {name} with {option}");
            set += 1;
        }
        assert!(set > 10, "{base}: {set} options were tried");
    }
}

#[test]
fn a_builtin_that_is_off_for_another_reason_says_which() {
    let (catalog, _) = read(
        "without { \"zizmor\" }",
        "workflows { ...Builtins.standardWorkflows(options) }",
    );
    assert_eq!(
        how(&catalog, "zizmor").as_deref(),
        Some("remove \"zizmor\" from options.without")
    );
    assert_eq!(
        how(&catalog, "hk").as_deref(),
        Some("add `...Builtins.hkFiles(options)` to files")
    );
    assert_eq!(
        how(&catalog, "mise").as_deref(),
        Some("add `...Builtins.miseFiles(options)` to files")
    );
    assert_eq!(
        how(&catalog, "upgrade").as_deref(),
        Some("add `[\"upgrade-scaffold\"] = Builtins.upgradeWorkflow(options)` to workflows")
    );
    let notes = by_name(&catalog);
    assert_eq!(
        notes["rust-ci"].note.as_deref(),
        Some("not for a repository with ecosystem = \"typescript\"")
    );
    assert_eq!(
        notes["gitignore"].note.as_deref(),
        Some("the options leave it on, but this config renders nothing of it")
    );
}
