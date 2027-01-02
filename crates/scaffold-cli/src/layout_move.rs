//! The step `render` takes before it evaluates a consumer's config: move a retired layout to `.scaffold/` (ADR-0062). The
//! package's own repository is left alone (ADR-0064).

use std::path::Path;

use scaffold_core::relocate::{Plan, RelocateError, plan, relocate};

use super::{EXIT_DRIFT, EXIT_REFUSED, Flags, Io, resolve};

/// The config path `render` goes on with: the one given, or where the move put it. `Err` carries the exit code when the
/// move is refused because a retired path and its new place both exist.
///
/// # Errors
/// Returns the message when a `git mv` or an import rewrite fails part-way.
pub(super) fn before_render(
    config: &str,
    cwd: &Path,
    flags: &Flags,
    io: &mut Io,
) -> Result<Result<String, i32>, String> {
    let config_path = resolve(cwd, config);
    if scaffold_core::own_repository::is_package_repository(&flags.root, &config_path) {
        return Ok(Ok(config.to_owned()));
    }
    let moves = match plan(&flags.root) {
        Plan::Nothing => return Ok(Ok(config.to_owned())),
        Plan::Both(reasons) => {
            let lines: Vec<String> = reasons.iter().map(|r| format!("  {r}")).collect();
            io.complain(&format!(
                "refused, nothing was written:\n{}",
                lines.join("\n")
            ));
            return Ok(Err(EXIT_REFUSED));
        }
        Plan::Moves(moves) => moves,
    };
    for m in &moves {
        io.say(&format!("{:<9} {} -> {}", "move", m.from, m.to));
    }
    if flags.dry_run {
        return Ok(Ok(config.to_owned()));
    }
    let relative = config_path
        .strip_prefix(&flags.root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| config.to_owned());
    match relocate(&flags.root, &moves, &relative) {
        Ok(new) => Ok(Ok(flags.root.join(new).display().to_string())),
        Err(RelocateError::Guarded(reasons)) => {
            let lines: Vec<String> = reasons.iter().map(|r| format!("  {r}")).collect();
            io.complain(&format!(
                "warning: the retired layout was not moved, render from a clean git tree to move it:\n{}",
                lines.join("\n")
            ));
            Ok(Ok(config.to_owned()))
        }
        Err(
            failure @ (RelocateError::Folder(_)
            | RelocateError::GitMove { .. }
            | RelocateError::File { .. }),
        ) => Err(failure.to_string()),
    }
}

/// The warnings for the retired paths a consumer's root still holds (#624), one line each. Empty for the package's own
/// repository. `render` leaves out the manifest, which the same render moves.
pub(super) fn retired_warnings(cmd: &str, config: &str, cwd: &Path, flags: &Flags) -> Vec<String> {
    if scaffold_core::own_repository::is_package_repository(&flags.root, &resolve(cwd, config)) {
        return Vec::new();
    }
    scaffold_core::relocate::retired(&flags.root)
        .into_iter()
        .filter(|r| cmd != "render" || r.path != scaffold_core::manifest::OLD_MANIFEST_PATH)
        .map(scaffold_core::relocate::Retired::warning)
        .collect()
}

/// Prints the warnings, or, under `--strict`, refuses with exit 3 before anything is written. `None` lets the command go on.
pub(super) fn report_retired(warnings: &[String], flags: &Flags, io: &mut Io) -> Option<i32> {
    if warnings.is_empty() {
        return None;
    }
    if flags.strict {
        let lines: Vec<String> = warnings
            .iter()
            .map(|w| format!("  {w} (--strict)"))
            .collect();
        io.complain(&format!(
            "refused, nothing was written:\n{}",
            lines.join("\n")
        ));
        return Some(EXIT_REFUSED);
    }
    for warning in warnings {
        io.complain(&format!("warning: {warning}"));
    }
    None
}

/// `check` on a consumer that still has a retired path fails with exit 4, as drift does (#623), and names each path and the fix.
pub(super) fn fail_retired(warnings: &[String], io: &mut Io) -> i32 {
    let lines: Vec<String> = warnings.iter().map(|w| format!("  {w}")).collect();
    io.complain(&format!(
        "check: {} retired path(s), so the repository is not on the .scaffold layout:\n{}",
        warnings.len(),
        lines.join("\n")
    ));
    EXIT_DRIFT
}
