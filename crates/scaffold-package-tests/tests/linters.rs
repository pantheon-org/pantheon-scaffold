//! The `markdownlint` and `biome` builtins (#491): the tools a repository already runs, which `options.markdownlint` and `options.biome` have the
//! scaffold pin and run. Off by default, so a consumer that does not opt in renders what it did before; `markdownlint` also takes `rumdl` out.

use scaffold_package_tests::pkg::{content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const PINS: &str = ".mise.toml";
const HOOKS: &str = ".scaffold/hk.shared.pkl";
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
