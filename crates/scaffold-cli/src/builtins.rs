//! `builtins`: what the pinned package offers, what this config has on, and how to switch on the rest.

use std::path::Path;

use scaffold_core::catalog::{Catalog, parse, render_text};
use scaffold_core::pkl::eval_expression_json;

use super::config::{config_path, eval_options};
use super::{EXIT_OK, Flags, Io, resolve};

/// `builtins`: one read-only evaluation of the config's hidden `catalog` member, printed as a list or as JSON. The package holds the
/// list, so the answer is about the version the repository uses. Exit 0 when it was read, 1 when it could not be.
pub(super) fn run_builtins(
    config: Option<&String>,
    cwd: &Path,
    flags: &Flags,
    io: &mut Io,
) -> Result<i32, String> {
    let path = resolve(cwd, &config_path(config, cwd, &flags.root)?);
    if !path.is_file() {
        return Err(format!(
            "{}: there is no config here. Give the config as the first argument, or set --root to the repository that holds it.",
            path.display()
        ));
    }
    let catalog = read_catalog(&path, flags)?;
    if flags.json {
        io.say(&serde_json::to_string(&catalog).map_err(|e| e.to_string())?);
    } else {
        io.say(&render_text(&catalog));
    }
    Ok(EXIT_OK)
}

/// The catalog of the package a config uses, as that config sees it.
pub(super) fn read_catalog(config: &Path, flags: &Flags) -> Result<Catalog, String> {
    let value = eval_expression_json(
        config,
        &flags.root,
        &eval_options(flags),
        "new JsonRenderer {}.renderValue(catalog)",
    )
    .map_err(|e| scaffold_core::catalog::explain(&e.to_string()))?;
    parse(value).map_err(|e| e.to_string())
}
