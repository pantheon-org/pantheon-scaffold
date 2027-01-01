//! The `rust-unused-deps` builtin (#424): cargo-shear in the `rust-ci` job, installed with mise from `.scaffold/mise/`. Off by
//! default, so a consumer that does not set `options.rustUnusedDeps` renders nothing new.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, eval, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const RUST_CI: &str = workflow_path!("ci-rust.yml");
const CONFIG: &str = ".scaffold/mise/mise.toml";
const LOCK: &str = ".scaffold/mise/mise.lock";
const TOOL: &str = "github:Boshen/cargo-shear";
const RUN: &str = "\"$CARGO_SHEAR_BIN\" --deny-warnings --locked";
const RUST: &str = "ecosystem = \"rust\"; toolchain = \"1.96.1\"";
/// The Builtins that put Node in the CI tool config.
const NO_NPM: &str = "without { \"aislop\"; \"ctxharness\" }";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; skills = false; binary = false; {options}; workflowLayout {{ [\"analysis\"] = \"separate\"; [\"testing\"] = \"separate\" }} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("rust-unused-deps.pkl");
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
fn a_consumer_that_does_not_opt_in_gets_no_step_and_no_tool() {
    let contract = render(RUST);
    assert!(!content(&contract, RUST_CI).contains("shear"));
    assert!(!content(&contract, CONFIG).contains("shear"));
    assert!(!content(&contract, LOCK).contains("shear"));
}

#[test]
fn opting_in_installs_cargo_shear_from_the_lock_and_fails_on_warnings_before_clippy() {
    let contract = render(&format!("{RUST}; rustUnusedDeps = true"));
    let job = content(&contract, RUST_CI);
    assert!(
        job.contains(&format!("install --locked {TOOL}")),
        "{job}"
    );
    let shear = job.find(RUN).unwrap_or_else(|| panic!("{job}"));
    assert!(shear < job.find("cargo clippy").unwrap(), "{job}");
    assert!(content(&contract, CONFIG).contains(&format!("\"{TOOL}\" = \"")));
    let lock = content(&contract, LOCK);
    for platform in ["linux-x64", "linux-arm64"] {
        let block = format!("[tools.\"{TOOL}\".\"platforms.{platform}\"]\nchecksum = \"sha256:");
        assert!(lock.contains(&block), "{lock}");
    }
}

#[test]
fn a_repository_with_no_npm_tool_gets_no_node() {
    let contract = render(&format!("{RUST}; rustUnusedDeps = true; {NO_NPM}"));
    assert!(!content(&contract, CONFIG).contains("\nnode = "));
    assert!(!content(&contract, LOCK).contains("[[tools.node]]"));
    let job = content(&contract, RUST_CI);
    assert!(!job.contains("which node"), "{job}");
}

#[test]
fn a_repository_that_does_not_opt_in_and_has_no_npm_tool_gets_no_ci_tool_config() {
    let contract = render(&format!("{RUST}; {NO_NPM}"));
    assert!(!has_file(&contract, CONFIG));
}

#[test]
fn this_repository_turns_on_the_check_it_ships() {
    let scaffold = read(".scaffold.pkl");
    assert!(
        scaffold.contains("\n  rustUnusedDeps = true\n"),
        ".scaffold.pkl does not turn on rustUnusedDeps"
    );
}

#[test]
fn a_repository_that_is_not_rust_cannot_opt_in() {
    let err = try_render("ecosystem = \"typescript\"; rustUnusedDeps = true").unwrap_err();
    assert!(
        err.contains("options.rustUnusedDeps is true but options.ecosystem is \"typescript\""),
        "{err}"
    );
}

#[test]
fn the_toggle_needs_its_builtin_and_the_job_it_changes() {
    for left_out in ["rust-unused-deps", "rust-ci"] {
        let err = try_render(&format!(
            "{RUST}; rustUnusedDeps = true; without {{ \"{left_out}\" }}"
        ))
        .unwrap_err();
        assert!(
            err.contains(&format!(
                "options.rustUnusedDeps is true but options.without leaves out \"{left_out}\""
            )),
            "{err}"
        );
    }
}
