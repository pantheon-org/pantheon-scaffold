//! What `upgrade` says when it is done, about what the repository does not use yet: the Builtins that are off, with the new ones marked, and
//! the files of its own that have no reason (ADR-0102).

use std::collections::BTreeSet;
use std::path::Path;

use scaffold_core::catalog::offers;
use scaffold_core::pkl::{eval_contract_json, eval_expression_json};

use super::adopt::in_scratch;
use super::builtins::read_catalog;
use super::config::eval_options;
use super::{Flags, Io};

/// Only the names, so nothing of the old config or its options is evaluated.
const NAMES: &str = "new JsonRenderer {}.renderValue(catalog.builtins.toList().map((b) -> b.name))";

/// Prints the warning and the list for the config as the upgrade left it. `before` is the config text the upgrade started from. The
/// upgrade is done by now, so a list that cannot be made is a warning.
pub(super) fn say_offers(config: &Path, before: &str, flags: &Flags, io: &mut Io) {
    // A contract this runner cannot read is newer than it: the new runner's `check` gives the same warning.
    let unset = eval_contract_json(config, &flags.root, &eval_options(flags))
        .and_then(|json| scaffold_core::contract::parse_contract(&json))
        .ok()
        .and_then(|contract| scaffold_core::local_files::unset_warning(&contract, &flags.root));
    if let Some(text) = unset {
        io.complain(&format!("warning: {text}"));
    }
    let catalog = match read_catalog(config, flags) {
        Ok(catalog) => catalog,
        Err(reason) => {
            io.complain(&format!(
                "warning: the Builtins that are off were not listed: {reason}"
            ));
            return;
        }
    };
    let names = names_before(before, flags);
    for line in offers(&catalog, names.as_ref()) {
        io.say(&line);
    }
    if names.is_none() {
        io.say("  (the version before has no list to compare with, so new ones are not marked)");
    }
}

/// The names of the Builtins in the package the config amended before the upgrade, or `None` for a package without a list.
fn names_before(before: &str, flags: &Flags) -> Option<BTreeSet<String>> {
    let package = scaffold_core::pins::amended_package(before)?;
    let value = in_scratch(&format!("amends \"{package}\"\n"), &[], |config| {
        eval_expression_json(config, &flags.root, &eval_options(flags), NAMES)
            .map_err(|e| e.to_string())
    })
    .ok()?;
    serde_json::from_value(value).ok()
}
