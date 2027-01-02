//! The check in `upgrade` against the real package, with the config in `.scaffold/`: it accepts or refuses a config for the reasons
//! `render` does, because both look for the repository's own files from its root (#942).

use std::path::Path;

use scaffold_core::pkl::EvalOptions;
use scaffold_core::upgrade::{Deps, SystemDeps};
use scaffold_package_tests::pkg::root;

const CONFIG: &str = ".scaffold/config.pkl";

fn put(repo: &Path, file: &str, text: &str) {
    let path = repo.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Asks the check in `upgrade` about the config of `repo`. The three answers about the repository are left for the runner to find, which is
/// what these tests are about.
fn evaluate(repo: &Path) -> Result<(), String> {
    let deps = SystemDeps {
        eval: EvalOptions {
            allow_files_under: vec![root().join("pkl")],
            ..EvalOptions::default()
        },
        ..SystemDeps::default()
    };
    deps.evaluate(&repo.join(CONFIG), repo)
        .map_err(|e| e.to_string())
}

/// A config that amends the package of this checkout, with `imports` before its options and `body` after them.
fn config(imports: &str, options: &str, body: &str) -> String {
    format!(
        "amends \"{}/pkl/Config.pkl\"\n{imports}\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; skills = false; releaseAutomerge = \"always\"; {options} }}\n{body}",
        root().display()
    )
}

#[test]
fn the_check_finds_the_renovate_file_of_the_repository_from_a_config_in_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        CONFIG,
        &config("", "dependencyDashboard = true", ""),
    );
    let error = evaluate(dir.path()).unwrap_err();
    assert!(
        error.contains("options.updater resolves to \"dependabot\""),
        "{error}"
    );
    put(dir.path(), ".github/renovate.json5", "{}\n");
    assert_eq!(evaluate(dir.path()), Ok(()));
}

#[test]
fn the_check_finds_the_coderabbit_file_of_the_repository_from_a_config_in_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    let package = root().join("pkl").display().to_string();
    put(
        dir.path(),
        ".scaffold/presets/review.pkl",
        &format!(
            "import \"{package}/Workflows.pkl\"\nimport \"{package}/Presets.pkl\"\n\nfunction apply(workflows: Mapping<String, Workflows.Workflow>): Mapping<String, Workflows.Workflow> =\n  Presets.amendWorkflow(workflows, \"pr-agent\", (w) -> (w) {{ name = \"Review\" }})\n"
        ),
    );
    put(
        dir.path(),
        CONFIG,
        &config(
            &format!(
                "import \"{package}/Builtins.pkl\"\nimport \"presets/review.pkl\" as review\n"
            ),
            "",
            "presets { \"presets/review.pkl\" }\nworkflows = review.apply(Builtins.standardWorkflows(options))\n",
        ),
    );
    assert_eq!(evaluate(dir.path()), Ok(()));
    put(dir.path(), ".coderabbit.yaml", "reviews: {}\n");
    let error = evaluate(dir.path()).unwrap_err();
    assert!(
        error.contains("workflow \"pr-agent\" is not a builtin"),
        "{error}"
    );
}
