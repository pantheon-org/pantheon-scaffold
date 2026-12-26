//! The `rust-idioms` builtin (ADR-0038): the idiomatic Rust rule, rendered as `.agents/rules/rust.md`, and the lints it names, added to the
//! `rust-ci` Clippy step. Off by default, so a consumer that does not set `options.rustIdioms` renders nothing new.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, eval, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const RULE: &str = ".agents/rules/rust.md";
const RUST_CI: &str = workflow_path!("ci-rust.yml");
const PLAIN_CLIPPY: &str = "cargo clippy --workspace --all-targets --locked -- -D warnings";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; skills = false; binary = false; {options}; workflowLayout {{ [\"analysis\"] = \"separate\"; [\"testing\"] = \"separate\" }} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("rust-idioms.pkl");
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
    let source = read("pkl/Builtins/rust-idioms/Builtin.pkl");
    let start = source.find("const lints: List<String> = List(").unwrap();
    let end = start + source[start..].find("\n)").unwrap();
    source[start..end]
        .lines()
        .skip(1)
        .map(|l| l.trim().trim_end_matches(',').trim_matches('"').to_owned())
        .collect()
}

#[test]
fn a_consumer_that_does_not_opt_in_gets_no_rule_and_no_extra_lint() {
    let contract = render("ecosystem = \"rust\"; toolchain = \"1.96.1\"");
    assert!(
        !has_file(&contract, RULE),
        "the rule is rendered by default"
    );
    assert!(
        content(&contract, RUST_CI).contains(PLAIN_CLIPPY),
        "the Clippy step changed without the option"
    );
}

#[test]
fn opting_in_renders_the_rule_as_an_owned_file() {
    let contract = render("ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustIdioms = true");
    assert_eq!(
        content(&contract, RULE),
        read("pkl/Builtins/rust-idioms/assets/rust.md")
    );
    let file = contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == RULE)
        .unwrap();
    assert_eq!(file["class"], "owned");
}

#[test]
fn opting_in_adds_every_lint_to_the_clippy_step_before_deny_warnings() {
    let contract = render("ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustIdioms = true");
    let flags: Vec<String> = builtin_lints().iter().map(|l| format!("-W {l}")).collect();
    let expected = format!(
        "cargo clippy --workspace --all-targets --locked -- {} -D warnings",
        flags.join(" ")
    );
    assert!(
        content(&contract, RUST_CI).contains(&expected),
        "{}",
        content(&contract, RUST_CI)
    );
}

#[test]
fn the_lints_keep_all_features_when_the_library_asks_for_it() {
    let contract = render(
        "ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustIdioms = true; features = \"all\"",
    );
    assert!(
        content(&contract, RUST_CI).contains(
            "cargo clippy --workspace --all-targets --all-features --locked -- -W clippy::cast_lossless"
        ),
        "{}",
        content(&contract, RUST_CI)
    );
}

#[test]
fn the_rule_names_every_lint_the_builtin_enforces() {
    let rule = read("pkl/Builtins/rust-idioms/assets/rust.md");
    let enforcement = &rule[rule.find("## Enforcement").unwrap()..];
    for lint in builtin_lints() {
        assert!(
            enforcement.contains(&format!("-W {lint}")),
            "the rule's clippy command does not name {lint}"
        );
        let key = lint.trim_start_matches("clippy::");
        assert!(
            enforcement.contains(&format!("{key} = \"warn\"")),
            "the rule's Cargo.toml example does not name {lint}"
        );
    }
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
}

#[test]
fn this_repository_turns_on_the_documentation_lints_and_the_rule_says_so() {
    let cargo = read("Cargo.toml");
    let rule = read("pkl/Builtins/rust-idioms/assets/rust.md");
    let enforcement = &rule[rule.find("## Enforcement").unwrap()..];
    for lint in ["missing_errors_doc", "missing_panics_doc"] {
        assert!(
            cargo.contains(&format!("\n{lint} = \"warn\"")),
            "Cargo.toml does not turn on clippy::{lint}"
        );
        assert!(
            enforcement.contains(lint),
            "the rule's Enforcement section does not name clippy::{lint}"
        );
    }
}

#[test]
fn a_repository_that_is_not_rust_cannot_opt_in() {
    let err = try_render("ecosystem = \"typescript\"; rustIdioms = true").unwrap_err();
    assert!(
        err.contains("options.rustIdioms is true but options.ecosystem is \"typescript\""),
        "{err}"
    );
}

#[test]
fn the_toggle_with_its_builtin_left_out_is_an_error() {
    let err =
        try_render("ecosystem = \"rust\"; toolchain = \"1.96.1\"; rustIdioms = true; without { \"rust-idioms\" }")
            .unwrap_err();
    assert!(
        err.contains("options.rustIdioms is true but options.without leaves out \"rust-idioms\""),
        "{err}"
    );
}
