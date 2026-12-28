//! `settings`: the GitHub security settings the config asks for, compared with the repository's own or turned on.

use std::path::Path;

use scaffold_core::settings::{Action, Target, run};

use super::config::{config_path, load_contract};
use super::telemetry::{git, origin};
use super::{EXIT_REFUSED, Env, Flags, Io, finish, resolve};

pub(super) fn run_settings(
    action: Action,
    config: Option<&String>,
    cwd: &Path,
    flags: &Flags,
    env: &Env,
    io: &mut Io,
) -> i32 {
    let result = settings(action, config, cwd, flags, env, io);
    finish(result, io)
}

/// Reads the config of the repository in `--root` and hands what it asks for to `scaffold_core::settings`, with the repository its
/// `origin` remote names.
fn settings(
    action: Action,
    config: Option<&String>,
    cwd: &Path,
    flags: &Flags,
    env: &Env,
    io: &mut Io,
) -> Result<i32, String> {
    let path = resolve(cwd, &config_path(config, cwd, &flags.root)?);
    let real = |path: &Path| {
        path.canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    if !path.is_file() {
        return Err(format!(
            "{}: there is no config here. Give the config as the first argument, or set --root to the repository that holds it.",
            path.display()
        ));
    }
    // One repository's config must not decide the settings of another.
    if !real(&path)?.starts_with(real(&flags.root)?) {
        io.complain(&format!(
            "refused: {} is not inside {}. Set --root to the repository that holds the config",
            path.display(),
            flags.root.display()
        ));
        return Ok(EXIT_REFUSED);
    }
    // git answers for the repository around a folder that is not one itself.
    let top = git(&flags.root, &["rev-parse", "--show-toplevel"]).unwrap_or_default();
    if top.is_empty() || real(Path::new(&top))? != real(&flags.root)? {
        io.complain(&format!(
            "refused: {} is not the root of a git repository. Run it from there, or set --root to it",
            flags.root.display()
        ));
        return Ok(EXIT_REFUSED);
    }
    let contract = load_contract(&path.display().to_string(), cwd, flags)?;
    let wanted = contract.security_settings.ok_or(
        "this config's package is older than options.securitySettings, so it does not say which settings the repository asks for. Move to a newer one with `pantheon-scaffold upgrade <version>`",
    )?;
    let repository = origin(&flags.root).ok_or_else(|| {
        format!(
            "{}: the `origin` remote is not a repository on github.com, so there is no repository to ask about. See it with `git remote get-url origin`",
            flags.root.display()
        )
    })?;
    let target = Target {
        repository: &repository,
        root: &flags.root,
        program: "gh",
        job: env
            .github_actions
            .then(|| env.github_repository.as_deref().unwrap_or_default()),
    };
    Ok(run(action, &wanted, &target, io.out, io.err))
}
