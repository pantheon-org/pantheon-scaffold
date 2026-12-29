//! The `site` command: which repository it is for. The preparation itself is `scaffold_core::site`.

use std::path::Path;

use scaffold_core::site::prepare;

use super::telemetry::origin;
use super::{EXIT_ERROR, EXIT_OK, Env, Io};

/// Prepares the site of the repository at `root`.
pub(crate) fn run_prepare(root: &Path, env: &Env, io: &mut Io) -> i32 {
    let named = env
        .github_repository
        .clone()
        .filter(|name| !name.is_empty());
    let repository = named.or_else(|| origin(root));
    match prepare(root, repository.as_deref()) {
        Ok(prepared) => {
            io.say(&prepared.to_string());
            EXIT_OK
        }
        Err(problems) => {
            io.complain(&problems.to_string());
            EXIT_ERROR
        }
    }
}
