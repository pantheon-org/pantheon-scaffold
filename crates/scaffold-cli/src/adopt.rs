//! What `init` and `migrate` share: the options and the package a new config starts from, and its evaluation before anything is written.

use std::path::Path;

use scaffold_core::config_name::{CONFIG_NAME, refuse_old_name_in_root};
use scaffold_core::init::Ecosystem;

use super::config::eval_options;
use super::gate::{Gate, gate};
use super::releases::newest_release;
use super::{EXIT_REFUSED, EXIT_USAGE, Env, Flags, Io, VERSION};

/// A new folder in the system's temporary space for the config that `init` evaluates before it writes anything, removed when
/// dropped. `tempfile` picks a random name and creates it only if nothing is there, so two callers never share one: a name built
/// from the process id and the clock was the same for two threads that asked in one tick of the clock (#767).
pub(super) fn scratch_dir() -> Result<tempfile::TempDir, String> {
    tempfile::Builder::new()
        .prefix("pantheon-scaffold-init-")
        .tempdir()
        .map_err(|e| format!("could not make a scratch folder: {e}"))
}

/// Which package the new config amends: the folder given with `--allow-local-package` (for working on the package, so no release
/// and no attestation), or a published release, with the checksum of its package file checked against the attestation of its
/// `checksums.txt` as `upgrade` does.
fn init_package(flags: &Flags, env: &Env) -> Result<scaffold_core::init::Package, String> {
    use scaffold_core::init::Package;
    use scaffold_core::upgrade::{RELEASE_BASE, SystemDeps, verified_checksum};
    if let Some(dir) = flags.local.first() {
        return Ok(Package::Local {
            dir: dir.display().to_string(),
            runner_version: VERSION.to_owned(),
        });
    }
    let version = match &flags.package_version {
        Some(version) => version.strip_prefix('v').unwrap_or(version).to_owned(),
        None => newest_release(flags, env, false)?.ok_or_else(|| {
            "no release found that qualifies (stable, not a draft, not known bad). Name one with --package-version".to_owned()
        })?,
    };
    let base = env.release_base.as_deref().unwrap_or(RELEASE_BASE);
    let checksum =
        verified_checksum(&version, base, &SystemDeps::default()).map_err(|e| e.to_string())?;
    Ok(Package::Release { version, checksum })
}

/// `init`: writes `scaffold.pkl` once for a new project and renders it. Nothing is written without `--write`; then the config is
/// evaluated against its package and the files it would write are listed. Nothing is written either when the render would be refused
/// (a file that is there and differs), and a failure after `scaffold.pkl` is written takes it back.
/// What `init` and `migrate` both start from: a `scaffold.pkl` text for the options and package, evaluated in a scratch folder
/// (so a repository with no `scaffold.pkl` yet can be rendered from it), and passed through the strict gate, because a project
/// must not start on a release that is known to be bad. Returns the exit code instead when it has to stop.
pub(super) struct Prepared {
    pub(super) text: String,
    pub(super) contract: scaffold_core::contract::Contract,
    pub(super) package_version: Option<String>,
    pub(super) request: scaffold_core::init::InitOptions,
    pub(super) package: scaffold_core::init::Package,
}

/// Evaluates a `scaffold.pkl` text in a scratch folder, with `files` (path and text) beside it, so that a repository with no
/// `scaffold.pkl` yet, and Presets not written yet, can be rendered from it.
pub(super) fn evaluate_text(
    text: &str,
    files: &[(String, String)],
    flags: &Flags,
) -> Result<scaffold_core::contract::Contract, String> {
    let json = in_scratch(text, files, |config| {
        scaffold_core::pkl::eval_contract_json(config, &flags.root, &eval_options(flags))
            .map_err(|e| e.to_string())
    })?;
    scaffold_core::contract::parse_contract(&json).map_err(|e| e.to_string())
}

/// Writes a config text and the files beside it in a scratch folder, and hands the config's path to `evaluate`.
pub(super) fn in_scratch<T>(
    text: &str,
    files: &[(String, String)],
    evaluate: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let scratch = scratch_dir()?;
    let write = |rel: &str, body: &str| -> Result<(), String> {
        let path = scratch.path().join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("could not make {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, body).map_err(|e| format!("could not write {}: {e}", path.display()))
    };
    write(CONFIG_NAME, text)?;
    for (rel, body) in files {
        write(rel, body)?;
    }
    evaluate(&scratch.path().join(CONFIG_NAME))
}

/// Reports the skills the repository ships and, when none was named on the command line, turns `skills` on for the one end-user skill
/// it has. Several end-user skills are a usage error, because only the person knows which one the scaffold should audit. Returns the exit
/// code when it has to stop.
fn use_shipped_skill(
    command: &str,
    root: &Path,
    request: &mut scaffold_core::init::InitOptions,
    io: &mut Io,
) -> Option<i32> {
    let skills = scaffold_core::skills::detect(root);
    for name in &skills.development {
        io.note(
            "skill",
            &format!(
                ".agents/skills/{name}/SKILL.md: a development skill, reported and not audited"
            ),
        );
    }
    if request.skill_name.is_some() {
        return None;
    }
    match skills.product.as_slice() {
        [] => None,
        [name] => {
            io.note("skill", &format!(
                "skills/{name}/SKILL.md: skills = true, skillName = \"{name}\": the scaffold audits it, and the first audit can fail below B"
            ));
            request.skills = true;
            request.skill_name = Some(name.clone());
            None
        }
        several => {
            io.complain(&format!(
                "{command} found {} skills under skills/: {}. Say which one the scaffold audits with --skills --skill-name <name>",
                several.len(),
                several.join(", ")
            ));
            Some(EXIT_USAGE)
        }
    }
}

/// `migrate` only: reads how the repository releases today, reports it as `release` lines, and sets the seed options from it.
fn seed_release(root: &Path, request: &mut scaffold_core::init::InitOptions, io: &mut Io) {
    let seed = scaffold_core::release_history::detect(root).seed();
    for line in &seed.report {
        io.note("release", &line.to_string());
    }
    request.seed_release_version = seed.version;
    request.seed_release_type = seed.release_type;
}

/// The options `init` and `migrate` write into `scaffold.pkl`, from the flags and the tools found at the root.
fn init_request(flags: &Flags) -> scaffold_core::init::InitOptions {
    // Without --ecosystem, --toolchain names a Rust project and a bare invocation is the default, typescript.
    let ecosystem = flags.ecosystem.unwrap_or(if flags.toolchain.is_some() {
        Ecosystem::Rust
    } else {
        Ecosystem::TypeScript
    });
    scaffold_core::init::InitOptions {
        ecosystem,
        toolchain: flags.toolchain.clone().unwrap_or_default(),
        binary: flags.binary,
        crate_name: flags.crate_name.clone(),
        skills: flags.skills,
        skill_name: flags.skill_name.clone(),
        composite_action: flags.composite_action,
        git_dependency_ignore: flags.git_dependency_ignore.clone(),
        features_all: flags.features_all,
        enable: scaffold_core::tools::enabled(&scaffold_core::tools::detect(&flags.root)),
        seed_release_version: None,
        seed_release_type: None,
        duplicate_ignore: flags.ignore_duplicate.clone(),
        telemetry: flags
            .telemetry
            .then_some(true)
            .or(flags.no_telemetry.then_some(false)),
    }
}

/// Asks once about `telemetry` when a write is coming, there is someone to ask and no flag answered. A write with nobody to ask
/// leaves it unanswered and says how to answer.
fn ask_telemetry(
    flags: &Flags,
    env: &Env,
    request: &mut scaffold_core::init::InitOptions,
    io: &mut Io,
) -> Result<(), String> {
    use scaffold_core::telemetry::{DISCLOSURE, is_yes};
    if request.telemetry.is_some() {
        return Ok(());
    }
    // A dry run writes no answer, so it asks and says nothing.
    if !flags.write {
        return Ok(());
    }
    match env.prompt {
        Some(prompt) => {
            io.say(DISCLOSURE);
            io.say("Report this repository's adoption? [y/N]");
            let mut answer = String::new();
            prompt()
                .read_line(&mut answer)
                .map_err(|e| format!("the answer could not be read: {e}"))?;
            request.telemetry = Some(is_yes(&answer));
        }
        _ => io.say(
            "telemetry  not answered: pass --telemetry to report adoption or --no-telemetry to record a no (`pantheon-scaffold telemetry` says what is sent)",
        ),
    }
    Ok(())
}

pub(super) fn prepare(
    command: &str,
    flags: &Flags,
    env: &Env,
    io: &mut Io,
) -> Result<Result<Prepared, i32>, String> {
    use scaffold_core::init::{config_text, validate_for};
    use scaffold_core::tools::Source;
    let mut request = init_request(flags);
    for found in scaffold_core::tools::detect(&flags.root) {
        let tool = found.tool;
        let note = match (tool.option, tool.replaces) {
            (Some(option), Some(builtin)) => {
                format!(
                    "{option} = true: the scaffold runs it and leaves its {builtin} out. To move to {builtin}, the scaffold's default, set {option} = false, remove {} and fix what {builtin} reports",
                    found.source
                )
            }
            (Some(option), None) => format!("{option} = true: the scaffold runs it"),
            (None, _) => match found.source {
                Source::Config(_) => "kept as it is, the scaffold has no Builtin for it".to_owned(),
                // A workflow can be one the scaffold replaces, so this does not say the step stays.
                Source::Workflow(_) => {
                    "the scaffold has no Builtin for it, so keep the step that runs it".to_owned()
                }
            },
        };
        io.note(
            "tool",
            &format!("{}: {} ({}): {note}", tool.kind, tool.name, found.source),
        );
    }
    if let Some(code) = use_shipped_skill(command, &flags.root, &mut request, io) {
        return Ok(Err(code));
    }
    if let Err(problem) = validate_for(command, &request) {
        io.complain(&problem.to_string());
        return Ok(Err(EXIT_USAGE));
    }
    if flags.local.len() > 1 {
        io.complain(&format!("{command} takes one --allow-local-package folder"));
        return Ok(Err(EXIT_USAGE));
    }
    if flags.telemetry && flags.no_telemetry {
        io.complain("--telemetry cannot be used with --no-telemetry");
        return Ok(Err(EXIT_USAGE));
    }
    if command == "init" && flags.as_presets {
        io.complain("--as-presets belongs to migrate");
        return Ok(Err(EXIT_USAGE));
    }
    if command == "init" && flags.accept_builtins {
        io.complain("--accept-builtins belongs to migrate");
        return Ok(Err(EXIT_USAGE));
    }
    if command != "migrate" && (!flags.keep.is_empty() || !flags.overwrite.is_empty()) {
        io.complain("--keep and --overwrite belong to migrate");
        return Ok(Err(EXIT_USAGE));
    }
    if flags.accept_builtins && flags.as_presets {
        io.complain(
            "--accept-builtins cannot be used with --as-presets: one replaces a drifted file, the other keeps it",
        );
        return Ok(Err(EXIT_USAGE));
    }
    if let Err(message) = refuse_old_name_in_root(&flags.root) {
        io.complain(&message.to_string());
        return Ok(Err(EXIT_REFUSED));
    }
    if let Some(existing) = scaffold_core::layout::present(&flags.root).first() {
        io.complain(&format!(
            "{existing} already exists in {}: {command} writes it once. Use upgrade to move it to another release.",
            flags.root.display()
        ));
        return Ok(Err(EXIT_REFUSED));
    }
    // After every refusal above, so a refused command prints nothing to stdout.
    ask_telemetry(flags, env, &mut request, io)?;
    if command == "migrate" {
        seed_release(&flags.root, &mut request, io);
    }
    let package = init_package(flags, env)?;
    let text = config_text(&request, &package).map_err(|e| e.to_string())?;
    let contract = evaluate_text(&text, &[], flags)?;
    let strict = Flags {
        strict: true,
        ..flags.clone()
    };
    match gate(
        &contract,
        &strict,
        scaffold_core::preflight::Mode::Render,
        env,
        io,
    )? {
        Gate::Stop(code) => Ok(Err(code)),
        Gate::Go(package_version) => Ok(Ok(Prepared {
            text,
            contract,
            package_version,
            request,
            package,
        })),
    }
}

/// Writes a file that must not exist yet, so a `scaffold.pkl` made in the meantime is never overwritten.
pub(super) fn write_new(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let failed = |e: std::io::Error| format!("{} could not be written: {e}", path.display());
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(failed)?
        .write_all(text.as_bytes())
        .map_err(|e| {
            let _ = std::fs::remove_file(path);
            failed(e)
        })
}

#[cfg(test)]
mod tests {
    use std::io::BufRead;

    use scaffold_core::relocate::NEW_CONFIG;

    use super::*;
    use crate::testutil::{go, init_answering};
    use crate::{EXIT_ERROR, EXIT_OK, Prompt};

    #[test]
    fn init_refuses_keep_and_overwrite_each_on_its_own() {
        let dir = tempfile::tempdir().unwrap();
        for flag in ["--keep", "--overwrite"] {
            let (code, _, err) = go(&["init", flag, "a.toml"], dir.path());
            assert_eq!(code, EXIT_USAGE, "{flag}: {err}");
            assert!(
                err.contains("--keep and --overwrite belong to migrate"),
                "{flag}: {err}"
            );
        }
    }

    fn config_of(dir: &Path) -> String {
        std::fs::read_to_string(dir.join(NEW_CONFIG)).expect("the config was written")
    }

    const ASKED: &str = "Report this repository's adoption? [y/N]";

    #[test]
    fn init_asks_at_a_terminal_and_writes_either_answer() {
        fn yes() -> Box<dyn BufRead> {
            Box::new(std::io::Cursor::new("y\n"))
        }
        fn no() -> Box<dyn BufRead> {
            Box::new(std::io::Cursor::new("\n"))
        }
        for (answer, line) in [
            (yes as Prompt, "telemetry = true"),
            (no, "telemetry = false"),
        ] {
            let dir = tempfile::tempdir().expect("a folder");
            let (code, out, err) = init_answering(dir.path(), &["--write"], Some(answer), None);
            assert_eq!(code, EXIT_OK, "{err}");
            assert!(out.contains(ASKED), "{out}");
            assert!(out.contains("No file contents, secrets"), "{out}");
            assert!(config_of(dir.path()).contains(line));
            // No runner to call back: the report is not built, and init still succeeds.
            assert_eq!(
                out.contains("could not be built"),
                line.ends_with("true"),
                "{out}"
            );
        }
    }

    #[test]
    fn a_flag_answers_and_nothing_is_asked_without_a_write_or_a_terminal() {
        fn unasked() -> Box<dyn BufRead> {
            panic!("nothing should be asked")
        }
        for (extra, line) in [
            (["--write", "--telemetry"], "telemetry = true"),
            (["--write", "--no-telemetry"], "telemetry = false"),
        ] {
            let dir = tempfile::tempdir().expect("a folder");
            let (code, out, err) = init_answering(dir.path(), &extra, Some(unasked), None);
            assert_eq!(code, EXIT_OK, "{err}");
            assert!(
                !out.contains(ASKED) && !out.contains("not answered"),
                "{out}"
            );
            assert!(config_of(dir.path()).contains(line));
        }
        let dir = tempfile::tempdir().expect("a folder");
        let (code, out, _) = init_answering(dir.path(), &[], Some(unasked), None);
        assert_eq!(code, EXIT_OK);
        assert!(!out.contains("telemetry  not answered"), "{out}");
        let (code, out, _) = init_answering(dir.path(), &["--write"], None, None);
        assert_eq!(code, EXIT_OK);
        assert!(out.contains("telemetry  not answered"), "{out}");
        assert!(!config_of(dir.path()).contains("telemetry ="));
    }

    #[test]
    fn init_refuses_both_answers_and_an_unreadable_one() {
        struct Closed;
        impl std::io::Read for Closed {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("closed"))
            }
        }
        fn broken() -> Box<dyn BufRead> {
            Box::new(std::io::BufReader::new(Closed))
        }
        let dir = tempfile::tempdir().expect("a folder");
        let (code, _, err) =
            init_answering(dir.path(), &["--telemetry", "--no-telemetry"], None, None);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.contains("cannot be used with --no-telemetry"), "{err}");
        let (code, _, err) = init_answering(dir.path(), &["--write"], Some(broken), None);
        assert_eq!(code, EXIT_ERROR);
        assert!(
            err.contains("the answer could not be read: closed"),
            "{err}"
        );
        assert!(!dir.path().join(NEW_CONFIG).exists());
    }

    #[test]
    fn the_scratch_folder_exists_while_it_is_held_and_is_removed_when_dropped() {
        let path = {
            let scratch = scratch_dir().expect("a scratch folder");
            assert!(scratch.path().is_dir());
            scratch.path().to_path_buf()
        };
        assert!(!path.exists(), "{} is still there", path.display());
    }

    #[test]
    fn scratch_folders_made_at_the_same_time_are_never_shared() {
        let start = std::sync::Barrier::new(16);
        let folders: Vec<_> = std::thread::scope(|scope| {
            let make = || {
                start.wait();
                (0..50)
                    .map(|_| scratch_dir().expect("a scratch folder"))
                    .collect::<Vec<_>>()
            };
            let threads: Vec<_> = (0..16).map(|_| scope.spawn(make)).collect();
            threads
                .into_iter()
                .flat_map(|thread| thread.join().expect("the thread ends"))
                .collect()
        });
        let paths: std::collections::HashSet<_> =
            folders.iter().map(tempfile::TempDir::path).collect();
        assert_eq!(paths.len(), folders.len());
    }
}
