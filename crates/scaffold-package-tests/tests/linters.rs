//! The `markdownlint` and `biome` builtins (#491): the tools a repository already runs, which `options.markdownlint` and `options.biome` have the
//! scaffold pin and run. Off by default, so a consumer that does not opt in renders what it did before; `markdownlint` also takes `rumdl` out.

use scaffold_package_tests::pkg::{content, eval, root};
use scaffold_package_tests::repo::{git, git_init, temp_dir};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const PINS: &str = ".mise.toml";
const HOOKS: &str = ".github/hk.shared.pkl";
const TASKS: &str = "mise.toml";
const RUMDL: &str = ".rumdl.toml";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; skills = false; binary = false; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.miseFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("linters.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn render(options: &str) -> Value {
    try_render(options).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

#[test]
fn a_consumer_that_does_not_opt_in_keeps_rumdl_and_gets_neither_tool() {
    let contract = render("ecosystem = \"typescript\"");
    assert!(has_file(&contract, RUMDL), "rumdl is the default");
    assert!(content(&contract, HOOKS).contains("[\"rumdl\"]"));
    for text in [
        content(&contract, PINS),
        content(&contract, HOOKS),
        content(&contract, TASKS),
    ] {
        assert!(!text.contains("markdownlint"), "{text}");
        assert!(!text.contains("biome"), "{text}");
    }
}

#[test]
fn markdownlint_is_pinned_run_by_the_hook_and_the_task_and_takes_rumdl_out() {
    let contract = render("ecosystem = \"typescript\"; markdownlint = true");
    assert!(!has_file(&contract, RUMDL), "rumdl is still rendered");
    assert!(content(&contract, PINS).contains("\"npm:markdownlint-cli2\" = \"0.24.2\""));
    assert!(!content(&contract, PINS).contains("rumdl"));
    let hooks = content(&contract, HOOKS);
    assert!(hooks.contains("[\"markdownlint\"]"), "{hooks}");
    assert!(hooks.contains("check = \"markdownlint-cli2 {{files}}\""));
    assert!(hooks.contains("fix = \"markdownlint-cli2 --fix {{files}}\""));
    assert!(!hooks.contains("rumdl"));
    assert!(content(&contract, TASKS).contains("markdownlint-cli2 '**/*.md'"));
    assert!(
        !has_file(&contract, ".markdownlint.yaml"),
        "the repository owns its configuration"
    );
}

#[test]
fn biome_is_pinned_and_run_by_the_hook_and_renders_no_configuration() {
    let contract = render("ecosystem = \"typescript\"; biome = true");
    assert!(
        has_file(&contract, RUMDL),
        "biome does not touch the Markdown linter"
    );
    assert!(content(&contract, PINS).contains("biome = \"2.5.8\""));
    let hooks = content(&contract, HOOKS);
    assert!(hooks.contains("[\"biome\"]"), "{hooks}");
    assert!(hooks.contains("check = \"biome check {{files}}\""));
    assert!(hooks.contains("fix = \"biome check --write {{files}}\""));
    assert!(
        !has_file(&contract, "biome.json"),
        "the repository owns biome.json"
    );
}

#[test]
fn the_two_options_together_leave_one_linter_for_each_kind_of_file() {
    let contract = render(
        "ecosystem = \"typescript\"; markdownlint = true; biome = true; without { \"rumdl\" }",
    );
    assert!(!has_file(&contract, RUMDL));
    let hooks = content(&contract, HOOKS);
    assert!(hooks.contains("[\"markdownlint\"]") && hooks.contains("[\"biome\"]"));
}

#[test]
fn an_option_with_its_builtin_left_out_is_an_error_that_names_both() {
    for (option, name) in [("markdownlint", "markdownlint"), ("biome", "biome")] {
        let err = try_render(&format!(
            "ecosystem = \"typescript\"; {option} = true; without {{ \"{name}\" }}"
        ))
        .unwrap_err();
        assert!(
            err.contains(&format!(
                "options.{option} is true but options.without leaves out \"{name}\""
            )),
            "{err}"
        );
    }
}

#[test]
fn the_builtins_are_named_in_the_without_list_of_the_package() {
    let err = try_render("ecosystem = \"typescript\"; without { \"nope\" }").unwrap_err();
    assert!(
        err.contains("biome") && err.contains("markdownlint"),
        "{err}"
    );
}

/// The extensions a `biome` or `markdownlint` step would rewrite.
const SCRIPTS: &[&str] = &["js", "jsx", "ts", "tsx", "mjs", "cjs", "json", "jsonc"];

/// The files of a contract with this class whose name ends in one of the extensions.
fn paths_of<'a>(contract: &'a Value, class: &str, extensions: &[&str]) -> Vec<&'a str> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["class"] == class)
        .filter_map(|f| f["path"].as_str())
        .filter(|path| extensions.iter().any(|e| path.ends_with(&format!(".{e}"))))
        .collect()
}

/// The text of one step of the shared hooks, from its name to the closing brace.
fn step<'a>(hooks: &'a str, name: &str) -> &'a str {
    let from = hooks.find(&format!("[\"{name}\"] {{")).unwrap();
    let body = &hooks[from..];
    &body[..body.find("\n    }").unwrap()]
}

#[test]
fn the_biome_and_markdownlint_steps_leave_every_scaffold_owned_file_alone() {
    let contract = render(
        "ecosystem = \"typescript\"; biome = true; markdownlint = true; scaffoldFirst = true",
    );
    let hooks = content(&contract, HOOKS);
    for (name, extensions) in [("biome", SCRIPTS), ("markdownlint", &["md"][..])] {
        let step = step(hooks, name);
        let owned = paths_of(&contract, "owned", extensions);
        assert!(
            !owned.is_empty(),
            "{name}: the render has no file to protect"
        );
        for path in owned {
            assert!(
                step.contains(&format!("\"{path}\"")),
                "{name} can rewrite {path}"
            );
        }
        for path in paths_of(&contract, "seed", extensions) {
            assert!(
                !step.contains(&format!("\"{path}\"")),
                "{name} skips the seed {path}"
            );
        }
    }
    assert!(step(hooks, "biome").contains("\".scaffold/manifest.json\""));
}

/// An executable that appends a line to every file it is given, in place of a formatter whose style differs from the scaffold's.
fn rewriting_tool(dir: &Path, name: &str) {
    let path = dir.join(name);
    let script = "#!/bin/sh\nfor f; do [ -f \"$f\" ] && echo >>\"$f\"; done\nexit 0\n";
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Real hk (it must be on the PATH) with stand-ins for the two formatters, over a commit that holds every rendered file.
#[test]
fn real_hk_keeps_the_formatters_off_the_owned_files_and_still_formats_the_repositorys_own() {
    let contract = render("ecosystem = \"typescript\"; biome = true; markdownlint = true");
    let repo = git_init();
    let write = |path: &str, text: &str| {
        let path = repo.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for f in contract["files"].as_array().unwrap() {
        write(
            f["path"].as_str().unwrap(),
            f["content"].as_str().unwrap_or(""),
        );
    }
    write(".scaffold/manifest.json", "{}\n");
    write("src/own.ts", "const a = 1\n");
    write("src/own.json", "{}\n");
    write("NOTES.md", "# Notes\n");
    git(repo.path(), &["add", "-A"]);
    let tools = temp_dir();
    rewriting_tool(tools.path(), "biome");
    rewriting_tool(tools.path(), "markdownlint-cli2");
    let path = format!(
        "{}:{}",
        tools.path().display(),
        std::env::var("PATH").unwrap()
    );
    for step in ["biome", "markdownlint"] {
        let output = Command::new("hk")
            .args(["run", "pre-commit", "--step", step])
            .current_dir(repo.path())
            .env("HK_MISE", "0")
            .env("PATH", &path)
            .output()
            .expect("hk runs: is it on the PATH?");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let read = |path: &str| std::fs::read_to_string(repo.path().join(path)).unwrap();
    for f in contract["files"].as_array().unwrap() {
        if f["class"] == "owned" {
            let path = f["path"].as_str().unwrap();
            assert_eq!(read(path), f["content"].as_str().unwrap(), "{path}");
        }
    }
    assert_eq!(read(".scaffold/manifest.json"), "{}\n");
    assert_eq!(read("src/own.ts"), "const a = 1\n\n");
    assert_eq!(read("src/own.json"), "{}\n\n");
    assert_eq!(read("NOTES.md"), "# Notes\n\n");
}
