//! The `scaffold-first` builtin (#1106): the agent rule that says to look at what the scaffold offers first. Off by default, so a consumer
//! that does not set `options.scaffoldFirst` renders nothing new.

use scaffold_package_tests::pkg::{content, eval, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const RULE: &str = ".agents/rules/scaffold-first.md";

fn render(options: &str) -> Result<Value, String> {
    let dir = temp_dir();
    let config = dir.path().join("scaffold-first.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\noptions {{ runnerVersion = \"0.1.9\"; {options} }}\nfiles {{ ...Builtins.toolingFiles(options) }}\n",
            root = root().display()
        ),
    )
    .unwrap();
    eval(&config)
}

fn rule(contract: &Value) -> Option<&Value> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == RULE)
}

#[test]
fn the_rule_renders_only_when_the_option_is_on() {
    assert!(rule(&render("").unwrap()).is_none(), "off by default");
    let contract = render("scaffoldFirst = true").unwrap();
    let file = rule(&contract).unwrap();
    assert_eq!(file["class"], "owned");
    assert_eq!(file["builtins"], serde_json::json!(["scaffold-first"]));
    assert_eq!(
        content(&contract, RULE),
        read("pkl/Builtins/scaffold-first/assets/scaffold-first.md")
    );
}

#[test]
fn the_rule_names_the_command_and_no_harness() {
    let text = read("pkl/Builtins/scaffold-first/assets/scaffold-first.md");
    assert!(text.contains("pantheon-scaffold builtins"), "{text}");
    for harness in ["Claude", "OpenCode", "Codex", "Copilot", "Cursor"] {
        assert!(
            !text.contains(harness),
            "the rule is one portable text: {harness}"
        );
    }
}

#[test]
fn the_option_with_its_builtin_left_out_is_an_error() {
    let err = render("scaffoldFirst = true; without { \"scaffold-first\" }").unwrap_err();
    assert!(
        err.contains(
            "options.scaffoldFirst is true but options.without leaves out \"scaffold-first\""
        ),
        "{err}"
    );
}
