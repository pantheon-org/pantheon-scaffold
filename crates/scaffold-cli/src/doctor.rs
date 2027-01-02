//! `doctor`: what a config holds and whether it is valid.

use std::path::Path;

use super::config::{config_path, eval_options};
use super::{EXIT_ERROR, EXIT_OK, Flags, Io, VERSION, resolve};

/// `doctor`: three read-only evaluations of the config (its options, the builtins that are present, the contract), reported as
/// one document. A problem is pkl's own text, so the command adds no rule. Exit 0 when valid, 1 when not valid or when
/// the verdict is unknown (the package predates the reads), so it never reports a pass it could not verify; never 4.
pub(super) fn run_doctor(
    config: Option<&String>,
    cwd: &Path,
    flags: &Flags,
    io: &mut Io,
) -> Result<i32, String> {
    use scaffold_core::doctor::{Inputs, build, render_text};
    use scaffold_core::pkl::{eval_contract_json, eval_expression_json};
    let path = resolve(cwd, &config_path(config, cwd, &flags.root)?);
    if !path.is_file() {
        return Err(format!(
            "{}: there is no config here. Give the config as the first argument, or set --root to the repository that holds it.",
            path.display()
        ));
    }
    let options = eval_options(flags);
    let read = |expression: &str| {
        let wrapped =
            format!("new JsonRenderer {{ omitNullProperties = false }}.renderValue({expression})");
        eval_expression_json(&path, &flags.root, &options, &wrapped).map_err(|e| e.to_string())
    };
    let inputs = Inputs {
        options: read("doctor.options"),
        builtins: read("doctor.builtins"),
        contract: eval_contract_json(&path, &flags.root, &options)
            .map_err(|e| e.to_string())
            .and_then(|json| {
                scaffold_core::contract::parse_contract(&json).map_err(|e| e.to_string())
            }),
    };
    let shown = path
        .strip_prefix(&flags.root)
        .unwrap_or(&path)
        .display()
        .to_string();
    // The warnings are what the repository would fail on once this config is rendered: a tracked cache folder (read from the rendered
    // script, so the check, the hook and the warning read one list) and a required check whose workflow is path-filtered. Neither changes
    // the verdict.
    let mut warnings = inputs
        .contract
        .as_ref()
        .map(|c| scaffold_core::cache_folders::warnings(c, &flags.root))
        .unwrap_or_default();
    warnings.extend(
        inputs
            .contract
            .as_ref()
            .map(|c| scaffold_core::skills::warnings(c, &flags.root))
            .unwrap_or_default(),
    );
    warnings.extend(
        inputs
            .contract
            .as_ref()
            .map(scaffold_core::telemetry::warnings)
            .unwrap_or_default(),
    );
    warnings.extend(
        inputs
            .contract
            .as_ref()
            .map(|c| scaffold_core::renamed_workflows::warnings(c, &flags.root))
            .unwrap_or_default(),
    );
    warnings.extend(
        inputs
            .contract
            .as_ref()
            .map(|c| scaffold_core::agent_policy::warnings(c, &flags.root))
            .unwrap_or_default(),
    );
    warnings.extend(
        inputs
            .contract
            .as_ref()
            .map(|c| scaffold_core::file_size::warnings(c, &flags.root))
            .unwrap_or_default(),
    );
    warnings.extend(scaffold_core::required_checks::warnings(
        &flags.root,
        inputs.contract.as_ref().ok(),
    ));
    warnings.extend(scaffold_core::release_history::warnings(&flags.root));
    warnings.extend(
        inputs
            .contract
            .as_ref()
            .map(|c| scaffold_core::hk_shared::warnings(c, &flags.root))
            .unwrap_or_default(),
    );
    if let (Ok(contract), Ok(manifest)) = (
        inputs.contract.as_ref(),
        scaffold_core::manifest::read_manifest(&flags.root),
    ) && let Some(text) = scaffold_core::attribution::warning(
        &scaffold_core::attribution::unrecorded(contract, &manifest),
    ) {
        warnings.push(text);
    }
    let mut report = build(&shown, VERSION, inputs);
    report.warnings = warnings;
    if flags.json {
        io.say(&serde_json::to_string(&report).map_err(|e| e.to_string())?);
    } else {
        io.say(&render_text(&report));
    }
    Ok(match report.valid {
        Some(true) => EXIT_OK,
        _ => EXIT_ERROR,
    })
}
