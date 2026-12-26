//! The `bdd` builtin (#663, ADR-0057): acceptance criteria written as Gherkin scenarios and run as tests. Off by default, so a consumer
//! that does not set `options.bdd` renders nothing new. On, it seeds `features/`, pins the runner in `.mise.toml`, adds the `test:bdd`
//! task there, renders the `bdd` workflow, and asks the issue forms for Given/When/Then checkbox items.

use scaffold_core::workflow_path;
use scaffold_package_tests::pkg::{content, eval, read, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::Value;

const README: &str = "features/README.md";
const EXAMPLE: &str = "features/example.feature";
const TS_STEPS: &str = "features/step_definitions/example.steps.cjs";
const RS_MANIFEST: &str = "features/Cargo.toml";
const RS_STEPS: &str = "features/tests/bdd.rs";
const RS_LOCK: &str = "features/Cargo.lock";
const MISE_PINS: &str = ".mise.toml";
const WORKFLOW: &str = workflow_path!("ci-bdd.yml");
const BUG_FORM: &str = ".github/ISSUE_TEMPLATE/bug_report.yml";
const ENHANCEMENT_FORM: &str = ".github/ISSUE_TEMPLATE/enhancement.yml";

const TYPESCRIPT: &str = "ecosystem = \"typescript\"; bdd = true";
const RUST: &str = "ecosystem = \"rust\"; toolchain = \"1.96.1\"; bdd = true";

fn try_render(options: &str) -> Result<Value, String> {
    let text = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ runnerVersion = \"0.4.0\"; skills = false; binary = false; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options); ...Builtins.miseFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    let dir = temp_dir();
    let config = dir.path().join("bdd.pkl");
    std::fs::write(&config, text).unwrap();
    eval(&config)
}

fn render(options: &str) -> Value {
    try_render(options).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn entry<'a>(contract: &'a Value, path: &str) -> Option<&'a Value> {
    contract["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
}

fn class(contract: &Value, path: &str) -> String {
    entry(contract, path).unwrap_or_else(|| panic!("{path} is not rendered"))["class"]
        .as_str()
        .unwrap_or("owned")
        .to_owned()
}

fn has_file(contract: &Value, path: &str) -> bool {
    entry(contract, path).is_some()
}

fn has_workflow(contract: &Value) -> bool {
    has_file(contract, WORKFLOW)
}

#[test]
fn a_consumer_that_does_not_opt_in_gets_no_bdd_file_pin_task_or_workflow() {
    for options in [
        "ecosystem = \"typescript\"",
        "ecosystem = \"rust\"; toolchain = \"1.96.1\"",
    ] {
        let contract = render(options);
        for path in [README, EXAMPLE, TS_STEPS, RS_MANIFEST, RS_STEPS, RS_LOCK] {
            assert!(
                !has_file(&contract, path),
                "{options}: {path} is rendered without the option"
            );
        }
        assert!(
            !has_workflow(&contract),
            "{options}: the bdd workflow is rendered without the option"
        );
        let pins = content(&contract, MISE_PINS);
        for word in ["cucumber", "test:bdd", "node ="] {
            assert!(
                !pins.contains(word),
                "{options}: .mise.toml names {word} without the option:\n{pins}"
            );
        }
    }
}

#[test]
fn opting_in_seeds_the_example_and_its_readme_for_both_ecosystems() {
    for options in [TYPESCRIPT, RUST] {
        let contract = render(options);
        for path in [README, EXAMPLE] {
            assert_eq!(class(&contract, path), "seed", "{options}: {path}");
        }
        assert_eq!(
            content(&contract, EXAMPLE),
            read("pkl/Builtins/bdd/assets/example.feature")
        );
        let readme = content(&contract, README);
        for needle in [
            "Given",
            "When",
            "Then",
            "- [ ]",
            "mise run test:bdd",
            "required",
        ] {
            assert!(
                readme.contains(needle),
                "{options}: the README does not mention {needle}"
            );
        }
    }
}

#[test]
fn typescript_seeds_commonjs_steps_and_pins_node_and_cucumber_js_with_the_task() {
    let contract = render(TYPESCRIPT);
    assert_eq!(class(&contract, TS_STEPS), "seed");
    assert_eq!(
        content(&contract, TS_STEPS),
        read("pkl/Builtins/bdd/assets/typescript/example.steps.cjs")
    );
    for path in [RS_MANIFEST, RS_STEPS, RS_LOCK] {
        assert!(
            !has_file(&contract, path),
            "typescript renders the Rust file {path}"
        );
    }
    let pins = content(&contract, MISE_PINS);
    let tools = read("pkl/Tools.pkl");
    for (key, constant) in [
        ("node", "node"),
        ("\"npm:@cucumber/cucumber\"", "cucumberJs"),
    ] {
        let version = tools
            .lines()
            .find_map(|l| l.strip_prefix(&format!("const {constant}: String = \"")))
            .unwrap_or_else(|| panic!("Tools.pkl has no {constant} pin"))
            .trim_end_matches('"');
        assert!(
            pins.contains(&format!("\n{key} = \"{version}\"")),
            ".mise.toml does not pin {key} at {version}:\n{pins}"
        );
    }
    assert!(pins.contains("\n[tasks.\"test:bdd\"]\n"), "{pins}");
    assert!(
        pins.contains("run = \"NODE_PATH=\\\"$(mise where npm:@cucumber/cucumber)/node_modules\\\" cucumber-js\""),
        "{pins}"
    );
}

#[test]
fn rust_seeds_a_standalone_crate_and_runs_it_with_cargo() {
    let contract = render(RUST);
    for path in [RS_MANIFEST, RS_STEPS] {
        assert_eq!(class(&contract, path), "seed", "{path}");
    }
    assert_eq!(class(&contract, RS_LOCK), "external");
    assert!(
        !has_file(&contract, TS_STEPS),
        "rust renders the TypeScript steps"
    );
    let manifest = content(&contract, RS_MANIFEST);
    assert!(
        manifest.contains("\n[workspace]\n"),
        "the crate must be its own workspace:\n{manifest}"
    );
    assert!(manifest.contains("harness = false"), "{manifest}");
    for dependency in ["cucumber = \"=", "tokio = { version = \"="] {
        assert!(
            manifest.contains(dependency),
            "{dependency} is not pinned exactly:\n{manifest}"
        );
    }
    let pins = content(&contract, MISE_PINS);
    assert!(pins.contains("\n[tasks.\"test:bdd\"]\n"), "{pins}");
    assert!(
        pins.contains("run = \"cargo test --manifest-path features/Cargo.toml --test bdd\""),
        "{pins}"
    );
    for word in ["cucumber-js", "\nnode ="] {
        assert!(!pins.contains(word), "rust pins {word}:\n{pins}");
    }
}

#[test]
fn the_workflow_runs_the_task_with_the_mise_ci_hardening() {
    for options in [TYPESCRIPT, RUST] {
        let contract = render(options);
        let workflow = content(&contract, WORKFLOW);
        for needle in [
            "name: bdd",
            "persist-credentials: false",
            "MISE_TRUSTED_CONFIG_PATHS",
            "GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}",
            "mise run test:bdd",
        ] {
            assert!(
                workflow.contains(needle),
                "{options}: bdd.yml does not contain {needle}:\n{workflow}"
            );
        }
    }
}

#[test]
fn the_workflow_runs_the_install_task_when_the_repository_has_one() {
    let contract = render(&format!("{TYPESCRIPT}; miseInstallTask = \"install\""));
    let workflow = content(&contract, WORKFLOW);
    assert!(
        workflow.contains("mise run \"$INSTALL_TASK\""),
        "{workflow}"
    );
}

#[test]
fn opting_in_asks_the_issue_forms_for_given_when_then_checkbox_items() {
    let off = render("ecosystem = \"typescript\"");
    let on = render(TYPESCRIPT);
    for form in [BUG_FORM, ENHANCEMENT_FORM] {
        let before = content(&off, form);
        let after = content(&on, form);
        assert!(
            !before.contains("Given"),
            "{form} asks for scenarios without the option"
        );
        assert!(
            after.contains("- [ ] Given "),
            "{form} does not show a Given/When/Then checkbox item:\n{after}"
        );
        assert!(
            after.contains(" When ") && after.contains(" Then "),
            "{form}:\n{after}"
        );
    }
}

#[test]
fn python_and_go_are_refused_until_their_runner_lands() {
    for ecosystem in ["python", "go"] {
        let err = try_render(&format!("ecosystem = \"{ecosystem}\"; bdd = true")).unwrap_err();
        assert!(
            err.contains(&format!(
                "options.bdd is true but options.ecosystem is \"{ecosystem}\""
            )),
            "{err}"
        );
    }
}

#[test]
fn the_option_with_a_builtin_it_needs_left_out_is_an_error() {
    for (options, left_out) in [
        (format!("{TYPESCRIPT}; without {{ \"bdd\" }}"), "bdd"),
        (format!("{TYPESCRIPT}; without {{ \"mise\" }}"), "mise"),
        (
            format!("{RUST}; without {{ \"rust-toolchain\"; \"rust-ci\"; \"cargo-deny\" }}"),
            "rust-toolchain",
        ),
    ] {
        let err = try_render(&options).unwrap_err();
        assert!(
            err.contains(&format!(
                "options.bdd is true but options.without leaves out \"{left_out}\""
            )),
            "{options}: {err}"
        );
    }
}
