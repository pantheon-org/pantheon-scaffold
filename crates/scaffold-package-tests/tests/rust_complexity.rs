//! The `rust-complexity` builtin (#291): clippy's complexity lints with thresholds in `clippy.toml`, added to the
//! `rust-ci` Clippy step and the `hk` pre-push clippy step. Off by default, so a consumer that does not set
//! `options.rustComplexity` renders nothing new.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, eval, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const CLIPPY_TOML: &str = "clippy.toml";
const RUST_CI: &str = workflow_path!("ci-rust.yml");
const HOOKS: &str = ".github/hk.shared.pkl";
const PLAIN_CLIPPY: &str = "cargo clippy --workspace --all-targets --locked -- -D warnings";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; skills = false; binary = false; {options}; workflowLayout {{ [\"analysis\"] = \"separate\"; [\"testing\"] = \"separate\" }} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("rust-complexity.pkl");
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

/// The `lints` list of the builtin, read from its source.
fn builtin_lints() -> Vec<String> {
    let source = read("pkl/Builtins/rust-complexity/Builtin.pkl");
    let start = source.find("const lints: List<String> = List(").unwrap();
    let end = start + source[start..].find("\n)").unwrap();
    source[start..end]
        .lines()
        .skip(1)
        .map(|l| l.trim().trim_end_matches(',').trim_matches('"').to_owned())
        .collect()
}

fn flags() -> String {
    builtin_lints()
        .iter()
        .map(|l| format!("-W {l}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn a_consumer_that_does_not_opt_in_gets_no_config_and_no_extra_lint() {
    let contract = render("ecosystem = \"rust\"; toolchain = \"1.96.1\"");
    assert!(
        !has_file(&contract, CLIPPY_TOML),
        "clippy.toml is rendered by default"
    );
    assert!(
        content(&contract, RUST_CI).contains(PLAIN_CLIPPY),
        "the Clippy step changed without the option"
    );
    assert!(
        content(&contract, HOOKS).contains(PLAIN_CLIPPY),
        "the hook clippy step changed without the option"
    );
}

#[test]
fn opting_in_renders_clippy_toml_as_an_owned_file_with_the_thresholds() {
    let contract = render("ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustComplexity = true");
    let text = content(&contract, CLIPPY_TOML);
    for line in [
        "cognitive-complexity-threshold = 15",
        "too-many-lines-threshold = 100",
        "too-many-arguments-threshold = 7",
        "type-complexity-threshold = 250",
    ] {
        assert!(text.contains(line), "{line} is missing from {text}");
    }
    let file = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == CLIPPY_TOML)
        .expect("clippy.toml is rendered");
    assert_eq!(file["class"], "owned");
}

#[test]
fn opting_in_adds_every_lint_to_the_ci_and_hook_clippy_steps_before_deny_warnings() {
    let contract = render("ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustComplexity = true");
    let expected = format!(
        "cargo clippy --workspace --all-targets --locked -- {} -D warnings",
        flags()
    );
    assert!(
        content(&contract, RUST_CI).contains(&expected),
        "{}",
        content(&contract, RUST_CI)
    );
    assert!(
        content(&contract, HOOKS).contains(&expected),
        "{}",
        content(&contract, HOOKS)
    );
}

#[test]
fn the_lints_keep_all_features_when_the_library_asks_for_it() {
    let contract = render(
        "ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustComplexity = true; features = \"all\"",
    );
    let expected = format!(
        "cargo clippy --workspace --all-targets --all-features --locked -- {} -D warnings",
        flags()
    );
    assert!(
        content(&contract, RUST_CI).contains(&expected),
        "{}",
        content(&contract, RUST_CI)
    );
    assert!(
        content(&contract, HOOKS).contains(&expected),
        "{}",
        content(&contract, HOOKS)
    );
}

#[test]
fn the_lints_and_rust_idioms_both_reach_the_clippy_step() {
    let contract = render(
        "ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustIdioms = true; rustComplexity = true",
    );
    let run = content(&contract, RUST_CI);
    assert!(run.contains("-W clippy::cast_lossless"), "{run}");
    assert!(run.contains(&flags()), "{run}");
    let idioms = run.find("-W clippy::cast_lossless").unwrap();
    let complexity = run.find(&flags()).unwrap();
    assert!(idioms < complexity, "{run}");
}

#[test]
fn this_repository_turns_on_the_lints_it_ships() {
    let cargo = read("Cargo.toml");
    for lint in builtin_lints() {
        let key = lint.trim_start_matches("clippy::");
        assert!(
            cargo.contains(&format!("\n{key} = \"warn\"")),
            "Cargo.toml does not turn on {lint}"
        );
    }
    let scaffold = read(".scaffold.pkl");
    assert!(
        scaffold.contains("\n  rustComplexity = true\n"),
        ".scaffold.pkl does not turn on rustComplexity"
    );
    let hook = read("hk.pkl");
    let expected = format!(
        "check = \"cargo clippy --workspace --all-targets --locked -- {} -D warnings\"",
        flags()
    );
    assert!(hook.contains(&expected), "hk.pkl has no {expected}");
    let rendered = render("ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustComplexity = true");
    assert_eq!(read(CLIPPY_TOML), content(&rendered, CLIPPY_TOML));
}

#[test]
fn a_repository_that_is_not_rust_cannot_opt_in() {
    let err = try_render("ecosystem = \"typescript\"; rustComplexity = true").unwrap_err();
    assert!(
        err.contains("options.rustComplexity is true but options.ecosystem is \"typescript\""),
        "{err}"
    );
}

#[test]
fn the_toggle_with_its_builtin_left_out_is_an_error() {
    let err = try_render(
        "ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustComplexity = true; without { \"rust-complexity\" }",
    )
    .unwrap_err();
    assert!(
        err.contains(
            "options.rustComplexity is true but options.without leaves out \"rust-complexity\""
        ),
        "{err}"
    );
}
