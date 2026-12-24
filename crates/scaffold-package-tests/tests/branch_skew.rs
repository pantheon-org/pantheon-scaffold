//! The `branch-skew` builtin: the script that refuses a push when `origin/main` changed a file the branch also changes, and the `hk`
//! pre-push step of `hk.shared.pkl` that runs it. On by default, so every consumer gets both; `options.without` leaves both out. What the
//! script does is tested by `pkl/Builtins/branch-skew/tests/check-branch-skew.bats`.

use scaffold_package_tests::pkg::{content, eval, mode, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const SCRIPT: &str = ".github/scripts/check-branch-skew.sh";
const HK_SHARED: &str = ".scaffold/hk.shared.pkl";
const STEP: &str = "[\"branch-skew\"]";

fn render(options: &str) -> Value {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.hkFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("branch-skew.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn has_file(contract: &Value, path: &str) -> bool {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == path)
}

/// The body of `function prePush()` in `hk.shared.pkl`, up to the first closing brace at column 0.
fn pre_push(contract: &Value) -> String {
    content(contract, HK_SHARED)
        .split("function prePush()")
        .nth(1)
        .expect("hk.shared.pkl has a prePush function")
        .split("\n}")
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn every_consumer_gets_the_script_and_the_pre_push_step_by_default() {
    let contract = render("");
    assert!(has_file(&contract, SCRIPT), "the script is not rendered");
    assert_eq!(mode(&contract, SCRIPT), "0755");
    let push = pre_push(&contract);
    assert!(push.contains(STEP), "the pre-push step is not rendered");
    assert!(
        push.contains("check = \"bash .github/scripts/check-branch-skew.sh\""),
        "the step runs the script with no file list: it compares commits, not staged files"
    );
    assert!(
        !content(&contract, HK_SHARED)
            .split("function prePush()")
            .next()
            .unwrap()
            .contains(STEP),
        "the step belongs to pre-push, not pre-commit"
    );
}

#[test]
fn the_step_is_rendered_for_an_ecosystem_that_is_not_rust_too() {
    let contract = render("ecosystem = \"typescript\"");
    assert!(has_file(&contract, SCRIPT));
    assert!(pre_push(&contract).contains(STEP));
}

#[test]
fn without_leaves_out_the_script_and_the_step() {
    let contract = render("without { \"branch-skew\" }");
    assert!(!has_file(&contract, SCRIPT));
    assert!(!content(&contract, HK_SHARED).contains(STEP));
    assert!(!content(&contract, HK_SHARED).contains("check-branch-skew"));
}

#[test]
fn the_rendered_script_is_the_asset_and_this_repositorys_own_copy_byte_for_byte() {
    let contract = render("");
    let asset = read("pkl/Builtins/branch-skew/assets/check-branch-skew.sh");
    assert_eq!(content(&contract, SCRIPT), asset);
    assert_eq!(read(SCRIPT), asset);
}
