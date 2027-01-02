//! Finding the config a command works on, and evaluating it.

use std::path::Path;

use scaffold_core::config_name::refuse_old_name;

use super::{Flags, VERSION, resolve};

/// The config path a command works on: the one given, after refusing the pre-0.2.0 name, or the one config in `root`
/// (`scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl`, ADR-0062).
pub(super) fn config_path(
    given: Option<&String>,
    cwd: &Path,
    root: &Path,
) -> Result<String, String> {
    use scaffold_core::layout::{FindError, find_config};
    if let Some(config) = given {
        refuse_old_name(&cwd.join(config)).map_err(|e| e.to_string())?;
        return Ok(config.clone());
    }
    match find_config(root) {
        Ok(found) => Ok(root.join(found).display().to_string()),
        Err(FindError::Missing) => Err(format!(
            "{}: {}. Give the config as the first argument, or set --root to the repository that holds it.",
            root.display(),
            FindError::Missing
        )),
        Err(error) => Err(format!("{}: {error}", root.display())),
    }
}

pub(super) fn eval_options(flags: &Flags) -> scaffold_core::pkl::EvalOptions {
    let cache_dir = flags
        .cache_dir
        .clone()
        .unwrap_or_else(|| flags.root.join(".pkl-gen/cache"));
    scaffold_core::pkl::EvalOptions {
        allow_files_under: flags.local.clone(),
        attempts: flags.attempts,
        cache_dir: Some(cache_dir),
        runner_version: Some(VERSION.to_owned()),
        renovate_config: flags
            .renovate_as_rendered
            .then(|| scaffold_core::renovate_move::RENDERED.to_owned()),
        // `--force` deletes an edited file the package dropped, so it is not the repository's own after this render.
        workflow_files: flags
            .force
            .then(|| scaffold_core::action_updates::workflow_files(&flags.root, true)),
        ..scaffold_core::pkl::EvalOptions::default()
    }
}

pub(super) fn load_contract(
    config: &str,
    cwd: &Path,
    flags: &Flags,
) -> Result<scaffold_core::contract::Contract, String> {
    let options = eval_options(flags);
    let json = scaffold_core::pkl::eval_contract_json(&resolve(cwd, config), &flags.root, &options)
        .map_err(|e| e.to_string())?;
    scaffold_core::contract::parse_contract(&json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::EXIT_ERROR;
    use crate::testutil::{flags, go, here};

    #[test]
    fn only_a_forced_run_lists_the_workflow_files_itself() {
        let plain = eval_options(&flags(&["render", "x.pkl", "--root", "/r"]));
        assert_eq!(plain.workflow_files, None);
        let forced = eval_options(&flags(&["render", "x.pkl", "--root", "/r", "--force"]));
        assert_eq!(forced.workflow_files, Some(Vec::new()));
    }

    #[test]
    fn without_a_config_argument_a_root_with_no_config_is_an_error_naming_the_three_places() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().display().to_string();
        for command in ["render", "contract", "check", "doctor"] {
            let (code, out, err) = go(&[command, "--root", &root], &here());
            assert_eq!(code, EXIT_ERROR, "{command}");
            assert_eq!(out, "", "{command}");
            assert!(
                err.contains(
                    "there is no scaffold config here (scaffold.pkl, .scaffold.pkl or .scaffold/config.pkl)"
                ),
                "{command}: {err}"
            );
        }
    }

    #[test]
    fn without_a_config_argument_two_configs_are_an_error_naming_both() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("scaffold.pkl"), "x").unwrap();
        std::fs::write(dir.path().join(".scaffold.pkl"), "y").unwrap();
        let root = dir.path().display().to_string();
        for command in ["render", "contract", "check", "doctor"] {
            let (code, _, err) = go(&[command, "--root", &root], &here());
            assert_eq!(code, EXIT_ERROR, "{command}");
            assert!(
                err.contains("scaffold.pkl and .scaffold.pkl are all scaffold configs"),
                "{command}: {err}"
            );
        }
    }

    #[test]
    fn the_pkl_options_come_from_the_flags() {
        let given = flags(&[
            "render",
            "x.pkl",
            "--allow-local-package",
            "p",
            "--attempts",
            "7",
            "--cache-dir",
            "/c",
            "--root",
            "/r",
        ]);
        let o = eval_options(&given);
        assert_eq!(
            (o.allow_files_under, o.attempts, o.cache_dir),
            (vec![PathBuf::from("/work/p")], 7, Some(PathBuf::from("/c")))
        );
        let o = eval_options(&flags(&["render", "x.pkl", "--root", "/r"]));
        assert_eq!(
            (o.attempts, o.cache_dir),
            (3, Some(PathBuf::from("/r/.pkl-gen/cache")))
        );
    }

    #[test]
    fn the_pkl_options_carry_this_runner_version_so_a_failed_evaluation_can_say_to_upgrade() {
        let o = eval_options(&flags(&["render", "x.pkl", "--root", "/r"]));
        assert_eq!(o.runner_version.as_deref(), Some(VERSION));
    }
}
