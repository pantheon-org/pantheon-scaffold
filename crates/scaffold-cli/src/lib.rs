//! The pantheon-scaffold command line, ported from `runner/src/cli.ts`.
//!
//! This build handles every command of the TypeScript runner: `--version`, `contract`, `render`, `check`, `detach`,
//! `freshness`, `latest` and `upgrade`; and `backlog`, which prints or publishes the issue order (`scaffold_core::backlog`).

use scaffold_core::config_name::{CONFIG_NAME, refuse_old_name_in_root};
use scaffold_core::init::Ecosystem;
use scaffold_core::relocate::NEW_CONFIG;
use std::ffi::OsStr;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

pub mod cli;
mod config;
mod detach;
mod doctor;
mod gate;
mod layout_move;
mod releases;
pub mod skill;
mod telemetry;
#[cfg(test)]
mod testutil;

use config::{config_path, eval_options, load_contract};
use detach::run_detach;
use doctor::run_doctor;
use gate::{Gate, gate};
use releases::{newest_release, run_freshness, run_latest};
use telemetry::{run_telemetry, show_first_report};

/// The version the binary was built for: `SCAFFOLD_VERSION` at build time, or 0.0.0 when it is not set.
pub const VERSION: &str = match option_env!("SCAFFOLD_VERSION") {
    Some(version) => version,
    None => "0.0.0",
};

/// Exit codes: 0 ok, 1 error, 2 usage, 3 refused (a hand edit, an existing file, the delete guard, an older package or
/// `--strict`), 4 drift (`check` found a difference).
pub const EXIT_OK: i32 = 0;
pub const EXIT_ERROR: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_REFUSED: i32 = 3;
pub const EXIT_DRIFT: i32 = 4;

/// The default age limit of `freshness`, in days.
pub const MAX_AGE_DAYS: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Flags {
    pub include_prereleases: bool,
    pub url: Option<String>,
    pub max_age_days: u64,
    pub root: PathBuf,
    pub dry_run: bool,
    pub force: bool,
    pub repair: bool,
    pub strict: bool,
    pub no_render: bool,
    pub config: Option<String>,
    pub cache_dir: Option<PathBuf>,
    pub local: Vec<PathBuf>,
    pub attempts: u32,
    /// `--ecosystem`, when it is given. Without it, `init` and `migrate` use `rust` if a toolchain is given and `typescript` otherwise.
    pub ecosystem: Option<Ecosystem>,
    pub toolchain: Option<String>,
    pub package_version: Option<String>,
    pub crate_name: Option<String>,
    pub skill_name: Option<String>,
    pub write: bool,
    /// `--telemetry` and `--no-telemetry`: the answer to the question `init` and `migrate` ask.
    pub telemetry: bool,
    pub no_telemetry: bool,
    /// `telemetry --print`.
    pub print: bool,
    pub as_presets: bool,
    pub accept_builtins: bool,
    /// `--keep <path>`: this drifted file is kept as a Preset.
    pub keep: Vec<String>,
    /// `--overwrite <path>`: this drifted file is replaced by the Builtin's.
    pub overwrite: Vec<String>,
    /// `--remove-orphans`: with `--write`, `migrate` deletes the files a replaced file named and nothing else does.
    pub remove_orphans: bool,
    /// `--ignore-duplicate <path>`: `migrate` keeps this workflow out of the duplicate check and writes it into `duplicateIgnore`.
    pub ignore_duplicate: Vec<String>,
    pub composite_action: bool,
    pub git_dependency_ignore: Vec<String>,
    pub features_all: bool,
    pub binary: bool,
    pub skills: bool,
    /// `contract --json`: print the contract instead of the summary. A seam for tests that read what a package renders.
    pub json: bool,
    /// Set by `migrate` itself, never by an argument: the repository has a Renovate file that shadows the rendered one, and the config is
    /// evaluated as if that file were already `.github/renovate.json5`, so the Builtin does not refuse it. `migrate` moves its rules.
    pub renovate_as_rendered: bool,
}

/// An absolute path with `.` and `..` folded away, like Node's `path.resolve`. Nothing is read from the disk.
fn resolve(cwd: &Path, value: &str) -> PathBuf {
    use std::path::Component;
    let joined = cwd.join(value);
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

struct Io<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
}

impl Io<'_> {
    fn say(&mut self, line: &str) {
        let _ = writeln!(self.out, "{line}");
    }

    fn complain(&mut self, text: &str) {
        let _ = writeln!(self.err, "{text}");
    }
}

/// What the command line reads from the environment, read once so a test can give its own.
#[derive(Debug, Default, Clone)]
pub struct Env {
    /// `PANTHEON_SCAFFOLD_FRESHNESS_URL`: where the freshness record is fetched from.
    pub freshness_url: Option<String>,
    /// `PANTHEON_SCAFFOLD_KNOWN_BAD_URL`: where the known-bad list is fetched from.
    pub known_bad_url: Option<String>,
    /// `GITHUB_TOKEN`, or `GH_TOKEN` when that is not set: sent to the GitHub API by `latest`.
    pub github_token: Option<String>,
    /// `PANTHEON_SCAFFOLD_RELEASE_BASE`: where `upgrade` downloads a release's checksums from.
    pub release_base: Option<String>,
    /// `GITHUB_REPOSITORY`: the `owner/name` a report names; unset, the `origin` remote says it.
    pub github_repository: Option<String>,
    /// This runner's own file, which the report script calls back.
    pub runner_exe: Option<PathBuf>,
    /// Reads one answer from the person. `None` when there is nobody to ask: standard input or output is not a terminal.
    pub prompt: Option<Prompt>,
}

/// Where a typed answer is read from.
pub type Prompt = fn() -> Box<dyn BufRead>;

/// There is someone to ask only when they can both read the question and type the answer.
fn someone_to_ask(stdin_is_terminal: bool, stdout_is_terminal: bool) -> Option<Prompt> {
    (stdin_is_terminal && stdout_is_terminal)
        .then_some((|| Box::new(std::io::stdin().lock())) as Prompt)
}

impl Env {
    pub fn from_process() -> Self {
        let var = |name: &str| std::env::var(name).ok();
        Self {
            freshness_url: var("PANTHEON_SCAFFOLD_FRESHNESS_URL"),
            known_bad_url: var("PANTHEON_SCAFFOLD_KNOWN_BAD_URL"),
            github_token: github_token(var("GITHUB_TOKEN"), var("GH_TOKEN")),
            release_base: var("PANTHEON_SCAFFOLD_RELEASE_BASE"),
            github_repository: var("GITHUB_REPOSITORY"),
            runner_exe: std::env::current_exe().ok(),
            prompt: someone_to_ask(
                std::io::stdin().is_terminal(),
                std::io::stdout().is_terminal(),
            ),
        }
    }
}

/// `GITHUB_TOKEN`, or `GH_TOKEN` when the first is not set at all. A variable that is set to nothing still counts as set,
/// as it does for the TypeScript runner's `??`.
fn github_token(github: Option<String>, gh: Option<String>) -> Option<String> {
    github.or(gh)
}

/// Runs the command line and returns the exit code. `cwd` is where relative paths start.
pub fn run<S: AsRef<OsStr>>(
    argv: &[S],
    cwd: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    run_with_env(argv, cwd, &Env::from_process(), out, err)
}

/// Like `run`, with the environment given instead of read.
pub fn run_with_env<S: AsRef<OsStr>>(
    argv: &[S],
    cwd: &Path,
    env: &Env,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut io = Io { out, err };
    let words: Vec<&OsStr> = argv.iter().map(AsRef::as_ref).collect();
    if let Some(spec) = cli::RunnerCli::spec_request(&words) {
        let _ = write!(io.out, "{spec}");
        return EXIT_OK;
    }
    let parsed = match cli::RunnerCli::parse_from(&words) {
        Ok(parsed) => parsed,
        Err(usage_rs::Error::Version { .. }) => {
            io.say(VERSION);
            return EXIT_OK;
        }
        Err(usage_rs::Error::Help { cmd, long }) => {
            if let Some(page) =
                cli::RunnerCli::render_help_styled(cmd, long, usage_rs::help::Style::PLAIN)
            {
                let _ = write!(io.out, "{page}");
            }
            return EXIT_OK;
        }
        Err(usage_rs::Error::HelpAll { cmd }) => {
            if let Some(page) = usage_rs::help::render_all(cli::RunnerCli::spec(), cmd) {
                let _ = write!(io.out, "{page}");
            }
            return EXIT_OK;
        }
        Err(usage_rs::Error::MissingArgsHelp { cmd }) => {
            if let Some(page) =
                cli::RunnerCli::render_help_styled(cmd, false, usage_rs::help::Style::PLAIN)
            {
                let _ = write!(io.err, "{page}");
            }
            return EXIT_USAGE;
        }
        Err(error) => {
            let message = usage_rs::render_failure_plain(cli::RunnerCli::spec(), &words, &error);
            let _ = write!(io.err, "{message}");
            return EXIT_USAGE;
        }
    };
    match cli::invoke(parsed, cwd) {
        cli::Invocation::Contract { config, flags } => {
            located("contract", config.as_ref(), cwd, &flags, env, &mut io)
        }
        cli::Invocation::Render { config, flags } => {
            located("render", config.as_ref(), cwd, &flags, env, &mut io)
        }
        cli::Invocation::Check { config, flags } => {
            located("check", config.as_ref(), cwd, &flags, env, &mut io)
        }
        cli::Invocation::Doctor { config, flags } => {
            finish(run_doctor(config.as_ref(), cwd, &flags, &mut io), &mut io)
        }
        cli::Invocation::Telemetry { config, flags } => finish(
            run_telemetry(config.as_ref(), cwd, &flags, env, &mut io),
            &mut io,
        ),
        cli::Invocation::Detach { flags } => finish(run_detach(&flags, &mut io), &mut io),
        cli::Invocation::Freshness { flags } => {
            finish(run_freshness(&flags, env, &mut io), &mut io)
        }
        cli::Invocation::Latest { flags } => finish(run_latest(&flags, env, &mut io), &mut io),
        cli::Invocation::Init { flags } => finish(run_init(&flags, env, &mut io), &mut io),
        cli::Invocation::Migrate { flags } => finish(run_migrate(&flags, env, &mut io), &mut io),
        cli::Invocation::Upgrade { version, flags } => {
            finish(run_upgrade(&version, &flags, env, &mut io), &mut io)
        }
        cli::Invocation::Skill(args) => skill::command(args, cwd, io.out, io.err),
        cli::Invocation::BacklogMigrateStatus { field, apply } => {
            let migration = scaffold_core::backlog::migrate::Migration {
                field: &field,
                apply,
            };
            scaffold_core::backlog::migrate::run(&migration, cwd, "gh", io.out, io.err)
        }
        cli::Invocation::Backlog {
            action,
            issues,
            dry_run,
            gate,
            readiness,
        } => run_backlog(
            action,
            issues.as_deref(),
            dry_run,
            (gate, readiness),
            cwd,
            &mut io,
        ),
    }
}

/// Runs `backlog render` or `publish` under the gate `--gate` and `--readiness` ask for; both together is a usage error.
fn run_backlog(
    action: scaffold_core::backlog::Action,
    source: Option<&str>,
    dry_run: bool,
    (gate, readiness): (Option<scaffold_core::backlog::GateName>, Option<String>),
    cwd: &Path,
    io: &mut Io,
) -> i32 {
    match scaffold_core::backlog::Gate::choose(gate, readiness) {
        Ok(gate) => scaffold_core::backlog::command(
            &scaffold_core::backlog::Request {
                action,
                source,
                dry_run,
                gate,
            },
            cwd,
            "gh",
            io.out,
            io.err,
        ),
        Err(problem) => {
            io.complain(&problem);
            EXIT_USAGE
        }
    }
}

/// A new folder in the system's temporary space for the config that `init` evaluates before it writes anything, removed when
/// dropped. `tempfile` picks a random name and creates it only if nothing is there, so two callers never share one: a name built
/// from the process id and the clock was the same for two threads that asked in one tick of the clock (#767).
fn scratch_dir() -> Result<tempfile::TempDir, String> {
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
struct Prepared {
    text: String,
    contract: scaffold_core::contract::Contract,
    package_version: Option<String>,
    request: scaffold_core::init::InitOptions,
    package: scaffold_core::init::Package,
}

/// Evaluates a `scaffold.pkl` text in a scratch folder, with `files` (path and text) beside it, so that a repository with no
/// `scaffold.pkl` yet, and Presets not written yet, can be rendered from it.
fn evaluate_text(
    text: &str,
    files: &[(String, String)],
    flags: &Flags,
) -> Result<scaffold_core::contract::Contract, String> {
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
    let json = scaffold_core::pkl::eval_contract_json(
        &scratch.path().join(CONFIG_NAME),
        &flags.root,
        &eval_options(flags),
    )
    .map_err(|e| e.to_string())?;
    scaffold_core::contract::parse_contract(&json).map_err(|e| e.to_string())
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
        io.say(&format!(
            "skill      .agents/skills/{name}/SKILL.md: a development skill, reported and not audited"
        ));
    }
    if request.skill_name.is_some() {
        return None;
    }
    match skills.product.as_slice() {
        [] => None,
        [name] => {
            io.say(&format!(
                "skill      skills/{name}/SKILL.md: skills = true, skillName = \"{name}\": the scaffold audits it, and the first audit can fail below B"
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
        io.say(&format!("release    {line}"));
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

fn prepare(
    command: &str,
    flags: &Flags,
    env: &Env,
    io: &mut Io,
) -> Result<Result<Prepared, i32>, String> {
    use scaffold_core::init::{config_text, validate_for};
    let mut request = init_request(flags);
    for found in scaffold_core::tools::detect(&flags.root) {
        let tool = found.tool;
        let note = match (tool.option, tool.replaces) {
            (Some(option), Some(builtin)) => {
                format!("{option} = true: the scaffold runs it and leaves its {builtin} out")
            }
            (Some(option), None) => format!("{option} = true: the scaffold runs it"),
            (None, _) => "kept as it is, the scaffold has no Builtin for it".to_owned(),
        };
        io.say(&format!(
            "tool       {}: {} ({}): {note}",
            tool.kind, tool.name, found.config
        ));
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
        io.complain(&message);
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

fn run_init(flags: &Flags, env: &Env, io: &mut Io) -> Result<i32, String> {
    use scaffold_core::apply::{Kind, Options, apply};
    let Prepared {
        text,
        contract,
        package_version,
        request,
        ..
    } = match prepare("init", flags, env, io)? {
        Ok(prepared) => prepared,
        Err(code) => return Ok(code),
    };
    let config_path = flags.root.join(NEW_CONFIG);
    let telemetry = request.telemetry == Some(true);
    let render = |dry_run| Options {
        dry_run,
        package_version: package_version.clone(),
        ..Options::default()
    };
    let plan = apply(&contract, &flags.root, &render(true)).map_err(|e| e.to_string())?;
    let refused = |refusals: &[String], io: &mut Io| {
        let lines: Vec<String> = refusals.iter().map(|r| format!("  {r}")).collect();
        io.complain(&format!(
            "refused {} file(s), nothing was written:\n{}",
            refusals.len(),
            lines.join("\n")
        ));
        EXIT_REFUSED
    };
    if !plan.refusals.is_empty() {
        return Ok(refused(&plan.refusals, io));
    }
    if !flags.write {
        io.say(".scaffold/config.pkl would be written:");
        io.say(text.trim_end());
        for action in &plan.actions {
            io.say(&format!("{:<9} {}", action.kind.name(), action.path));
        }
        let files = plan
            .actions
            .iter()
            .filter(|a| matches!(a.kind, Kind::Create | Kind::Update | Kind::Seed))
            .count();
        io.say(&format!(
            "dry run: init would write .scaffold/config.pkl and {files} file(s). Run again with --write to write them."
        ));
        return Ok(EXIT_OK);
    }
    write_new(&config_path, &text)?;
    let report = match apply(&contract, &flags.root, &render(false)) {
        Ok(report) => report,
        Err(e) => {
            let _ = std::fs::remove_file(&config_path);
            return Err(e.to_string());
        }
    };
    if !report.refusals.is_empty() {
        let _ = std::fs::remove_file(&config_path);
        return Ok(refused(&report.refusals, io));
    }
    for action in &report.actions {
        io.say(&format!("{:<9} {}", action.kind.name(), action.path));
    }
    io.say(&format!(
        "init: wrote .scaffold/config.pkl and {} file(s). Next: run mise lock, then commit.",
        report.written
    ));
    if telemetry {
        show_first_report(&config_path, flags, env, &contract, io);
    }
    Ok(EXIT_OK)
}

struct Migration {
    flags: Flags,
    shadowing: Option<String>,
    text: String,
    contract: scaffold_core::contract::Contract,
    package_version: Option<String>,
    request: scaffold_core::init::InitOptions,
    package: scaffold_core::init::Package,
    report: scaffold_core::migrate::Report,
    resolved: scaffold_core::migrate::Resolved,
    accepted: Vec<String>,
    presets: Vec<scaffold_core::migrate::PresetFile>,
    moved: Option<scaffold_core::renovate_move::Move>,
    /// The files the replaced files named and nothing that stays does (#536), deleted by `--remove-orphans --write`.
    orphans: Vec<scaffold_core::orphans::Orphan>,
    counts: String,
}

fn print_migration_report(report: &scaffold_core::migrate::Report, io: &mut Io) -> String {
    use scaffold_core::migrate::Class;
    for (to, from) in &report.moved {
        io.say(&format!("{:<10} {from} -> {to}", "move"));
    }
    for entry in &report.entries {
        io.say(&format!("{:<10} {}", entry.class.label(), entry.path));
        if entry.class == Class::Drifted {
            io.say("           what differs, yours against the scaffold's file:");
            for line in &entry.explanation {
                io.say(&format!("             - {line}"));
            }
            io.say(&format!(
                "           --keep {}: your file stays, as a Preset, and no longer follows the scaffold",
                entry.path
            ));
            io.say(&format!(
                "           --overwrite {}: the scaffold's file replaces yours; git must hold yours",
                entry.path
            ));
        }
        if entry.text_differs {
            io.say("           equal as YAML, different text: --write replaces it with the render's text");
        }
    }
    format!(
        "{} identical, {} drifted, {} new, {} per-repo",
        report.count(Class::Identical),
        report.count(Class::Drifted),
        report.count(Class::New),
        report.count(Class::PerRepo)
    )
}

/// One `orphaned` line per file a replaced file leaves behind, and how to delete them.
fn print_orphans(orphans: &[scaffold_core::orphans::Orphan], remove: bool, io: &mut Io) {
    for orphan in orphans {
        io.say(&format!(
            "orphaned   {}: named by {}, which the scaffold's file replaces, and by nothing that stays",
            orphan.path, orphan.used_by
        ));
    }
    if orphans.is_empty() {
        return;
    }
    io.say(&if remove {
        format!(
            "           --remove-orphans: --write deletes the {} orphaned file(s); git must hold them",
            orphans.len()
        )
    } else {
        format!(
            "           --remove-orphans with --write deletes the {} orphaned file(s); git must hold them",
            orphans.len()
        )
    });
}

/// Under a `preset` line, what the kept file has beyond the scaffold's (#543), so a policy worth sharing is filed rather than left
/// in one repository's Preset.
fn print_additions(preset: &scaffold_core::migrate::PresetFile, io: &mut Io) {
    if preset.adds.is_empty() {
        io.say(&format!(
            "           adds nothing beyond the scaffold's file: --overwrite {} would lose nothing of yours",
            preset.target
        ));
        return;
    }
    io.say("           adds beyond the scaffold's file:");
    for line in &preset.adds {
        io.say(&format!("             - {line}"));
    }
    io.say("           an addition other repositories would want belongs in pantheon-scaffold: file an issue (migrate-repository skill, \"Findings to feed back\")");
}

fn renovate_preset_path(
    root: &Path,
    presets: &[scaffold_core::migrate::PresetFile],
) -> Result<String, String> {
    (1..100)
        .map(|n| match n {
            1 => "presets/renovate.pkl".to_owned(),
            n => format!("presets/renovate-{n}.pkl"),
        })
        .find(|path| {
            !presets.iter().any(|p| &p.path == path) && !root.join(".scaffold").join(path).exists()
        })
        .ok_or_else(|| "there are too many Presets named renovate".to_owned())
}

fn verify_renovate_move(
    contract: &scaffold_core::contract::Contract,
    plan: &scaffold_core::renovate_move::Move,
) -> Result<(), String> {
    use scaffold_core::renovate_move::RENDERED;
    // The same proof for the Renovate move: every rule and setting of the old file must be in the rendered one.
    let file = contract
        .files
        .iter()
        .find(|f| f.path == RENDERED)
        .ok_or_else(|| {
            format!(
                "{RENDERED} is not rendered, so the rules of {} have nowhere to go; nothing was written",
                plan.source
            )
        })?;
    let rendered =
        scaffold_core::render::final_content(file, &contract.pins).map_err(|e| e.to_string())?;
    plan.verify(&rendered).map_err(|e| e.to_string())
}

impl Migration {
    fn resolve(&mut self, io: &mut Io) -> Result<Option<i32>, String> {
        use scaffold_core::init::module_address;
        use scaffold_core::migrate::{Bulk, Choices, verbatim_presets_of};
        let choices = Choices {
            keep: self.flags.keep.clone(),
            overwrite: self.flags.overwrite.clone(),
            bulk: if self.flags.as_presets {
                Some(Bulk::Keep)
            } else if self.flags.accept_builtins {
                Some(Bulk::Overwrite)
            } else {
                None
            },
        };
        let resolved = match self.report.resolve(&choices) {
            Ok(resolved) => resolved,
            Err(message) => {
                io.complain(&message);
                return Ok(Some(EXIT_USAGE));
            }
        };
        self.accepted = if !resolved.overwrite.is_empty() || self.flags.accept_builtins {
            let paths: Vec<&str> = resolved.overwrite.iter().map(String::as_str).collect();
            match accept_drifted(&self.flags, &paths, io) {
                Ok(paths) => paths,
                Err(code) => return Ok(Some(code)),
            }
        } else {
            Vec::new()
        };
        if !resolved.keep.is_empty() || !resolved.undecided.is_empty() {
            if !resolved.undecided.is_empty() {
                return self.undecided(&resolved, io);
            }
            let genfile_import =
                module_address(&self.package, "GenFiles.pkl").map_err(|e| e.to_string())?;
            self.presets = verbatim_presets_of(
                &self.report,
                &self.flags.root,
                &genfile_import,
                &resolved.keep,
            )
            .map_err(|e| e.to_string())?;
        }
        self.resolved = resolved;
        Ok(None)
    }

    fn undecided(
        &self,
        resolved: &scaffold_core::migrate::Resolved,
        io: &mut Io,
    ) -> Result<Option<i32>, String> {
        if self.flags.write {
            let lines: Vec<String> = resolved
                .undecided
                .iter()
                .map(|path| format!("  {path}"))
                .collect();
            io.complain(&format!(
                "refused: {} drifted file(s) have no choice and would be lost, nothing was written:\n{}\nChoose for each one: --keep <path> keeps it as a Preset, --overwrite <path> replaces it with the Builtins' file (git must hold the old one).\nOr choose for all of them: --as-presets keeps each one, --accept-builtins replaces each.",
                resolved.undecided.len(),
                lines.join("\n")
            ));
            return Ok(Some(EXIT_REFUSED));
        }
        // A dry run that has not chosen yet shows what replacing the unchosen files would leave behind.
        let mut replaced: std::collections::BTreeSet<String> =
            resolved.undecided.iter().cloned().collect();
        replaced.extend(resolved.overwrite.iter().cloned());
        let orphans = self.find_orphans(&replaced)?;
        print_orphans(&orphans, self.flags.remove_orphans, io);
        io.say(&format!(
            "migrate: {}. Nothing was written. --write is refused while a drifted file has no choice; --keep <path> or --overwrite <path> chooses for one file, --as-presets keeps every unchosen one as a Preset and --accept-builtins replaces every unchosen one with the Builtins' file.",
            self.counts
        ));
        Ok(Some(EXIT_OK))
    }

    /// The files the `replaced` ones name and nothing that stays after the write does (#536). What stays is every rendered file,
    /// except a seed the repository already has, which keeps its own text, and every file of the repository's own.
    fn find_orphans(
        &self,
        replaced: &std::collections::BTreeSet<String>,
    ) -> Result<Vec<scaffold_core::orphans::Orphan>, String> {
        use scaffold_core::contract::FileClass;
        use scaffold_core::migrate::Class;
        use scaffold_core::orphans::{Text, find};
        let read = |path: &str| {
            std::fs::read(self.flags.root.join(path))
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .map(|text| Text::new(path, &text))
        };
        let old: Vec<Text> = replaced.iter().filter_map(|path| read(path)).collect();
        if old.is_empty() {
            return Ok(Vec::new());
        }
        let theirs: std::collections::BTreeSet<&str> = self
            .report
            .entries
            .iter()
            .filter(|e| matches!(e.class, Class::PerRepo | Class::SeedKept | Class::External))
            .map(|e| e.path.as_str())
            .collect();
        let rendered = self
            .contract
            .files
            .iter()
            .filter(|f| f.class != FileClass::External && !theirs.contains(f.path.as_str()))
            .map(|f| {
                scaffold_core::render::final_content(f, &self.contract.pins)
                    .map(|text| Text::new(&f.path, &text))
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let own: Vec<Text> = theirs.iter().filter_map(|path| read(path)).collect();
        Ok(find(&self.flags.root, &old, &rendered, &own))
    }

    /// `--remove-orphans --write`: git must hold every orphan, or nothing is written. Returns the exit code when it refuses.
    fn guard_orphans(&self, io: &mut Io) -> Option<i32> {
        if !(self.flags.write && self.flags.remove_orphans) || self.orphans.is_empty() {
            return None;
        }
        let paths: Vec<&str> = self.orphans.iter().map(|o| o.path.as_str()).collect();
        let reasons = scaffold_core::guard::delete_guard(&self.flags.root, &paths);
        if reasons.is_empty() {
            return None;
        }
        io.complain(&format!(
            "refused: --remove-orphans needs git to hold what it deletes, nothing was written:\n  {}",
            reasons.join("\n  ")
        ));
        Some(EXIT_REFUSED)
    }

    /// Last, after every other write, so a failed write leaves the orphans where they were. Git holds them.
    fn delete_orphans(&self, io: &mut Io) -> Result<(), String> {
        if !self.flags.remove_orphans {
            return Ok(());
        }
        for orphan in &self.orphans {
            std::fs::remove_file(self.flags.root.join(&orphan.path))
                .map_err(|e| format!("{} could not be deleted: {e}", orphan.path))?;
            io.say(&format!(
                "deleted    {}: orphaned by {}",
                orphan.path, orphan.used_by
            ));
        }
        Ok(())
    }

    fn move_renovate(&mut self) -> Result<(), String> {
        use scaffold_core::init::module_address;
        use scaffold_core::renovate_move;
        let Some(source) = &self.shadowing else {
            return Ok(());
        };
        let genfile_import =
            module_address(&self.package, "GenFiles.pkl").map_err(|e| e.to_string())?;
        let presets_import =
            module_address(&self.package, "Presets.pkl").map_err(|e| e.to_string())?;
        let path = renovate_preset_path(&self.flags.root, &self.presets)?;
        let plan = renovate_move::plan(
            &self.flags.root,
            source,
            &path,
            &genfile_import,
            &presets_import,
        )
        .map_err(|e| e.to_string())?;
        self.presets.push(plan.preset.clone());
        self.moved = Some(plan);
        Ok(())
    }

    fn apply_presets(&mut self, io: &mut Io) -> Result<(), String> {
        use scaffold_core::init::config_text_with;
        use scaffold_core::migrate::classify;
        use scaffold_core::renovate_move;
        if self.presets.is_empty() {
            return Ok(());
        }
        let paths: Vec<String> = self.presets.iter().map(|p| p.path.clone()).collect();
        self.text =
            config_text_with(&self.request, &self.package, &paths).map_err(|e| e.to_string())?;
        let beside: Vec<(String, String)> = self
            .presets
            .iter()
            .map(|p| (p.path.clone(), p.text.clone()))
            .collect();
        self.contract = evaluate_text(&self.text, &beside, &self.flags)?;
        // The proof that a Preset keeps its file: with the Presets applied, nothing may be left that differs.
        self.report = classify(&self.contract, &self.flags.root).map_err(|e| e.to_string())?;
        self.report
            .entries
            .retain(|e| Some(&e.path) != self.shadowing.as_ref());
        let not_kept: Vec<_> = self
            .report
            .drifted()
            .into_iter()
            .filter(|e| self.resolved.keep.contains(&e.path))
            .collect();
        if !not_kept.is_empty() {
            let lines: Vec<String> = not_kept.iter().map(|e| format!("  {}", e.path)).collect();
            return Err(format!(
                "the Presets do not reproduce {} file(s), so nothing was written:\n{}",
                lines.len(),
                lines.join("\n")
            ));
        }
        if let Some(plan) = &self.moved {
            verify_renovate_move(&self.contract, plan)?;
        }
        for preset in self
            .presets
            .iter()
            .filter(|p| self.moved.as_ref().is_none_or(|m| m.preset.path != p.path))
        {
            io.say(&format!(
                "preset     {}  keeps {}",
                preset.path, preset.target
            ));
            print_additions(preset, io);
        }
        if let Some(plan) = &self.moved {
            io.say(&format!(
                "move       {}  Renovate reads it before {}, so the scaffold's rules would never apply; {} adds its rules to {} and --write deletes it",
                plan.source,
                renovate_move::RENDERED,
                plan.preset.path,
                renovate_move::RENDERED
            ));
            for line in &plan.carried {
                io.say(&format!("           carried: {line}"));
            }
            for line in &plan.left_out {
                io.say(&format!("           left out: {line}"));
            }
        }
        Ok(())
    }

    fn apply_options(
        &self,
        dry_run: bool,
        presets: std::collections::BTreeMap<String, String>,
    ) -> scaffold_core::apply::Options {
        scaffold_core::apply::Options {
            dry_run,
            package_version: self.package_version.clone(),
            adopt: self.report.adopt_overwriting(&self.resolved.overwrite),
            presets,
            ..scaffold_core::apply::Options::default()
        }
    }

    fn kept_suffix(&self) -> String {
        if self.presets.is_empty() {
            String::new()
        } else {
            format!(", {} Preset(s)", self.presets.len())
        }
    }

    fn delete_moved(&self, io: &mut Io) -> Result<(), String> {
        use scaffold_core::renovate_move::RENDERED;
        let Some(plan) = &self.moved else {
            return Ok(());
        };
        // Last, so a refused or failed write leaves the old file where it was. It is in git, which is the way back.
        std::fs::remove_file(self.flags.root.join(&plan.source)).map_err(|e| {
            format!(
                "{} could not be deleted (delete it by hand: Renovate would read it instead of {RENDERED}): {e}",
                plan.source
            )
        })?;
        io.say(&format!(
            "deleted {}: its rules are in {}",
            plan.source, plan.preset.path
        ));
        Ok(())
    }

    fn run_apply(&mut self, io: &mut Io) -> Result<i32, String> {
        use scaffold_core::apply::apply;
        let hashes = self
            .presets
            .iter()
            .map(|p| (p.path.clone(), scaffold_core::manifest::sha256(&p.text)))
            .collect::<std::collections::BTreeMap<_, _>>();
        let plan = apply(
            &self.contract,
            &self.flags.root,
            &self.apply_options(true, hashes.clone()),
        )
        .map_err(|e| e.to_string())?;
        if !plan.refusals.is_empty() {
            io.complain(&format!(
                "refused {} file(s), nothing was written:\n  {}",
                plan.refusals.len(),
                plan.refusals.join("\n  ")
            ));
            return Ok(EXIT_REFUSED);
        }
        if !self.flags.write {
            io.say(&format!(
                "migrate: {}. Nothing was written. Run again with --write to write scaffold.pkl{} and the new files.",
                self.counts,
                self.kept_suffix()
            ));
            return Ok(EXIT_OK);
        }
        let mut written_files: Vec<PathBuf> = Vec::new();
        let undo = |files: &[PathBuf]| files.iter().for_each(|f| drop(std::fs::remove_file(f)));
        for preset in &self.presets {
            let path = self.flags.root.join(".scaffold").join(&preset.path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("could not make {}: {e}", parent.display()))?;
            }
            if let Err(e) = write_new(&path, &preset.text) {
                undo(&written_files);
                return Err(e);
            }
            written_files.push(path);
        }
        let config_path = self.flags.root.join(NEW_CONFIG);
        if let Err(e) = write_new(&config_path, &self.text) {
            undo(&written_files);
            return Err(e);
        }
        written_files.push(config_path);
        let written = match apply(
            &self.contract,
            &self.flags.root,
            &self.apply_options(false, hashes),
        ) {
            Ok(done) if done.refusals.is_empty() => done.written,
            Ok(done) => {
                undo(&written_files);
                io.complain(&format!(
                    "refused {} file(s):\n  {}",
                    done.refusals.len(),
                    done.refusals.join("\n  ")
                ));
                return Ok(EXIT_REFUSED);
            }
            Err(e) => {
                undo(&written_files);
                return Err(e.to_string());
            }
        };
        self.delete_moved(io)?;
        self.delete_orphans(io)?;
        let kept = self.kept_suffix();
        io.say(&format!(
            "migrate: {}. Wrote .scaffold/config.pkl{kept} and {written} file(s). Next: run mise lock, then commit.",
            self.counts
        ));
        if !self.accepted.is_empty() {
            io.say("replaced by --accept-builtins (the git diff of the adoption commit is the full record):");
            for path in &self.accepted {
                io.say(&format!("  {path}"));
            }
        }
        Ok(EXIT_OK)
    }
}

/// `migrate`: brings an existing repository under the scaffold. It renders the Builtins for the options in memory and lists, for
/// each file, whether it is identical to the Builtin, drifted from it, or new, and which files are the repository's own. Nothing is
/// written without `--write`. `--write` is refused while any file has drifted, unless `--as-presets` keeps each drifted file as a
/// Preset: then the config with the Presets is evaluated first, and every file must come out identical or nothing is written.
/// Otherwise it writes `scaffold.pkl` and the new files, and overwrites only the YAML files that are equal to the render and
/// differ in their text.
fn run_migrate(flags: &Flags, env: &Env, io: &mut Io) -> Result<i32, String> {
    use scaffold_core::migrate::classify;
    use scaffold_core::renovate_move;
    let shadowing = renovate_move::shadowing(&flags.root);
    let flags = Flags {
        renovate_as_rendered: shadowing.is_some(),
        ..flags.clone()
    };
    let Prepared {
        text,
        contract,
        package_version,
        request,
        package,
    } = match prepare("migrate", &flags, env, io)? {
        Ok(prepared) => prepared,
        Err(code) => return Ok(code),
    };
    let mut report = classify(&contract, &flags.root).map_err(|e| e.to_string())?;
    // The old Renovate file is reported as a move below, not as a file of the repository's own.
    report
        .entries
        .retain(|e| Some(&e.path) != shadowing.as_ref());
    let counts = print_migration_report(&report, io);
    let shape = if request.binary {
        scaffold_core::release_history::ReleaseShape::CargoDist
    } else {
        scaffold_core::release_history::ReleaseShape::Published
    };
    for warning in scaffold_core::release_history::detect(&flags.root).release_warnings(shape) {
        io.say(&format!("warning    {warning}"));
    }
    for warning in scaffold_core::hk_shared::warnings(&contract, &flags.root) {
        io.say(&format!("warning    {warning}"));
    }
    for warning in scaffold_core::duplicates::warnings(&contract, &flags.root) {
        io.say(&format!("duplicate  {warning}"));
    }
    for warning in scaffold_core::own_report::warnings(&contract, &flags.root) {
        io.say(&format!("report     {warning}"));
    }
    let mut migration = Migration {
        flags,
        shadowing,
        text,
        contract,
        package_version,
        request,
        package,
        report,
        resolved: scaffold_core::migrate::Resolved::default(),
        accepted: Vec::new(),
        presets: Vec::new(),
        moved: None,
        orphans: Vec::new(),
        counts,
    };
    if let Some(code) = migration.resolve(io)? {
        return Ok(code);
    }
    migration.move_renovate()?;
    migration.apply_presets(io)?;
    let replaced = migration.resolved.overwrite.clone();
    migration.orphans = migration.find_orphans(&replaced)?;
    print_orphans(&migration.orphans, migration.flags.remove_orphans, io);
    if let Some(code) = migration.guard_orphans(io) {
        return Ok(code);
    }
    let code = migration.run_apply(io)?;
    if code == EXIT_OK && migration.flags.write && migration.request.telemetry == Some(true) {
        show_first_report(
            &migration.flags.root.join(NEW_CONFIG),
            &migration.flags,
            env,
            &migration.contract,
            io,
        );
    }
    Ok(code)
}

/// `--accept-builtins`: the drifted files are replaced by the render, so git must hold what they held, because a write that fails
/// part-way does not restore the files it already replaced. Returns the paths that will be replaced, to be named after a successful
/// write, or the exit code when `--write` is refused. A dry run reports the check and what it would replace, and writes nothing.
fn accept_drifted(flags: &Flags, paths: &[&str], io: &mut Io) -> Result<Vec<String>, i32> {
    if paths.is_empty() {
        io.say("no file has drifted, so --accept-builtins replaces nothing");
        return Ok(Vec::new());
    }
    let reasons = scaffold_core::guard::replace_guard(&flags.root, paths);
    if flags.write && !reasons.is_empty() {
        io.complain(&format!(
            "refused: --accept-builtins needs git to hold what it replaces, nothing was written:\n  {}",
            reasons.join("\n  ")
        ));
        return Err(EXIT_REFUSED);
    }
    if !flags.write {
        io.say(&if reasons.is_empty() {
            format!(
                "git guard: ok, {} file(s) to replace are tracked and the tree is clean",
                paths.len()
            )
        } else {
            format!(
                "git guard: a write would be refused:\n  {}",
                reasons.join("\n  ")
            )
        });
        io.say(&format!("would replace {} file(s)", paths.len()));
    }
    Ok(paths.iter().map(|p| (*p).to_owned()).collect())
}

/// Writes a file that must not exist yet, so a `scaffold.pkl` made in the meantime is never overwritten.
fn write_new(path: &Path, text: &str) -> Result<(), String> {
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

fn run_upgrade(version: &str, flags: &Flags, env: &Env, io: &mut Io) -> Result<i32, String> {
    use scaffold_core::upgrade::{SystemDeps, UpgradeOptions, upgrade};
    let options = UpgradeOptions {
        config: flags.config.clone(),
        dry_run: flags.dry_run,
        force: flags.force,
        no_render: flags.no_render,
        strict: flags.strict,
        base_url: env.release_base.clone(),
        ..UpgradeOptions::default()
    };
    let deps = SystemDeps {
        eval: eval_options(flags),
        ..SystemDeps::default()
    };
    let report = upgrade(&flags.root, version, &options, &deps).map_err(|e| e.to_string())?;
    if let Some(refusal) = &report.refusal {
        io.complain(&format!(
            "refused, nothing was changed:\n  {refusal} (--strict)"
        ));
        return Ok(EXIT_REFUSED);
    }
    for warning in &report.warnings {
        io.complain(&format!("warning: {warning}"));
    }
    let verb = if report.dry_run {
        "would change"
    } else {
        "changed"
    };
    for change in &report.changes {
        io.say(&format!("{verb}  {change}"));
    }
    if report.dry_run {
        if !flags.no_render {
            preview_plan(version, &options, flags, io);
        }
        io.say("dry run: the release was verified, nothing was changed");
        return Ok(EXIT_OK);
    }
    if let Some(code) = report.render_exit.filter(|code| *code != 0) {
        io.complain(&format!("upgrade: the pins are updated, but the render exited {code}. Fix what it reports and run render again."));
        return Ok(code);
    }
    let hint = if report.render_exit.is_none() {
        ", run render with the new runner"
    } else {
        ""
    };
    io.say(&format!("upgraded {} -> {}{hint}", report.from, report.to));
    // After the render with the new runner, which moves the layout; what is still retired is what it could not move.
    let config = flags.config.clone().unwrap_or_else(|| {
        scaffold_core::layout::find_config(&flags.root)
            .map(str::to_owned)
            .unwrap_or_default()
    });
    for warning in layout_move::retired_warnings("upgrade", &config, &flags.root, flags) {
        io.complain(&format!("warning: {warning}"));
    }
    say_telemetry_notice(&flags.root.join(&config), &mut *io);
    Ok(EXIT_OK)
}

/// The file plan of a dry run (#396). A plan that cannot be made is a warning: the release is still verified.
fn preview_plan(
    version: &str,
    options: &scaffold_core::upgrade::UpgradeOptions,
    flags: &Flags,
    io: &mut Io,
) {
    use scaffold_core::upgrade::SystemDeps;
    let planned = scratch_dir().and_then(|scratch| {
        let deps = SystemDeps {
            eval: eval_options(flags),
            trusted: Some(scratch.path().to_path_buf()),
            ..SystemDeps::default()
        };
        io.say("the file plan of the new runner, made on a throwaway copy:");
        scaffold_core::upgrade_preview::preview(
            &flags.root,
            scratch.path(),
            version,
            options,
            &deps,
        )
    });
    match planned {
        Ok(0) => {}
        Ok(code) => io.complain(&format!(
            "warning: the render after this upgrade would exit {code}, as reported above"
        )),
        Err(reason) => io.complain(&format!("warning: the file plan was not made: {reason}")),
    }
}

/// After an upgrade: the config that never answered about `telemetry` is told the option exists.
fn say_telemetry_notice(config: &Path, io: &mut Io) {
    if let Some(notice) = std::fs::read_to_string(config)
        .ok()
        .and_then(|text| scaffold_core::telemetry::upgrade_notice(&text))
    {
        io.say(&notice);
    }
}

/// An error stops the command with exit 1 and its message.
fn finish(result: Result<i32, String>, io: &mut Io) -> i32 {
    result.unwrap_or_else(|message| {
        io.complain(&message);
        EXIT_ERROR
    })
}

/// Runs `contract`, `render` or `check` on the config given, or on the one found in `--root` when none is given.
fn located(
    cmd: &str,
    given: Option<&String>,
    cwd: &Path,
    flags: &Flags,
    env: &Env,
    io: &mut Io,
) -> i32 {
    match config_path(given, cwd, &flags.root) {
        Ok(config) => command(cmd, &config, cwd, flags, env, io),
        Err(message) => {
            io.complain(&message);
            EXIT_ERROR
        }
    }
}

fn command(cmd: &str, config: &str, cwd: &Path, flags: &Flags, env: &Env, io: &mut Io) -> i32 {
    match command_inner(cmd, config, cwd, flags, env, io) {
        Ok(code) => code,
        Err(message) => {
            io.complain(&message);
            EXIT_ERROR
        }
    }
}

fn command_inner(
    cmd: &str,
    config: &str,
    cwd: &Path,
    flags: &Flags,
    env: &Env,
    io: &mut Io,
) -> Result<i32, String> {
    let moved;
    let config = if cmd == "render" {
        match layout_move::before_render(config, cwd, flags, io)? {
            Ok(path) => {
                moved = path;
                moved.as_str()
            }
            Err(code) => return Ok(code),
        }
    } else {
        config
    };
    if cmd == "render" || cmd == "check" {
        let warnings = layout_move::retired_warnings(cmd, config, cwd, flags);
        if cmd == "check" && !warnings.is_empty() {
            return Ok(layout_move::fail_retired(&warnings, io));
        }
        if let Some(code) = layout_move::report_retired(&warnings, flags, io) {
            return Ok(code);
        }
    }
    let contract = load_contract(config, cwd, flags)?;
    if cmd == "check"
        && let Some(code) = fail_moved(&contract, config, cwd, flags, io)?
    {
        return Ok(code);
    }
    if cmd == "check"
        && let Some(code) = fail_stale_listeners(&contract, config, cwd, flags, io)
    {
        return Ok(code);
    }
    if cmd == "contract" && flags.json {
        let text = serde_json::to_string(&contract).map_err(|e| e.to_string())?;
        io.say(&text);
        return Ok(EXIT_OK);
    }
    if cmd == "contract" {
        let hatch = &contract.escape_hatch;
        io.say(&format!(
            "contract ok: {} files, {} pins, escape hatch {} of {} constructs",
            contract.files.len(),
            contract.pins.len(),
            hatch.uses,
            hatch.constructs
        ));
        return Ok(EXIT_OK);
    }
    let presets = read_presets(&contract, &resolve(cwd, config), &flags.root)?;
    let mode = mode_for(cmd);
    let package_version = match gate(&contract, flags, mode, env, io)? {
        Gate::Stop(code) => return Ok(code),
        Gate::Go(version) => version,
    };
    if cmd == "render" {
        let notices = changed_default_notices(&contract, &resolve(cwd, config))?;
        if flags.strict && !notices.is_empty() {
            let lines: Vec<String> = notices
                .iter()
                .map(|notice| format!("  {notice} (--strict)"))
                .collect();
            io.complain(&format!(
                "refused, nothing was written:\n{}",
                lines.join("\n")
            ));
            return Ok(EXIT_REFUSED);
        }
        for notice in notices {
            io.complain(&format!("warning: {notice}"));
        }
    }
    for warning in scaffold_core::tools::warnings(&contract, &flags.root)
        .into_iter()
        .chain(scaffold_core::skills::warnings(&contract, &flags.root))
        .chain(scaffold_core::hk_shared::warnings(&contract, &flags.root))
        .chain(scaffold_core::telemetry::warnings(&contract))
    {
        io.complain(&format!("warning: {warning}"));
    }
    if cmd == "check" {
        run_check(&contract, flags, &presets, io)
    } else {
        // Before anything is written: a tracked cache folder fails the no-cache-files check this render may be about to add.
        for warning in scaffold_core::cache_folders::warnings(&contract, &flags.root) {
            io.complain(&format!("warning: {warning}"));
        }
        let manifest = manifest_place(&flags.root, &resolve(cwd, config));
        let turned_on =
            !flags.dry_run && !flags.root.join(scaffold_core::telemetry::WORKFLOW).exists();
        let code = run_render(&contract, flags, package_version, &presets, manifest, io)?;
        if turned_on {
            show_first_report(&resolve(cwd, config), flags, env, &contract, io);
        }
        Ok(code)
    }
}

/// `check` writes nothing, so an older package only warns there; `render` refuses it.
fn mode_for(cmd: &str) -> scaffold_core::preflight::Mode {
    if cmd == "check" {
        scaffold_core::preflight::Mode::Check
    } else {
        scaffold_core::preflight::Mode::Render
    }
}

fn render_options(
    flags: &Flags,
    package_version: Option<String>,
    presets: &PresetInputs,
) -> scaffold_core::apply::Options {
    scaffold_core::apply::Options {
        force: flags.force,
        dry_run: flags.dry_run,
        repair: flags.repair,
        strict: flags.strict,
        package_version,
        presets: presets.hashes.clone(),
        ..scaffold_core::apply::Options::default()
    }
}

/// The Preset files a config applies (see `scaffold_core::presets`): what the contract lists, with their hashes, and the files in
/// `presets/` or `.scaffold/presets/` that nothing lists.
struct PresetInputs {
    config_name: String,
    listed: Vec<String>,
    hashes: std::collections::BTreeMap<String, String>,
    unused: Vec<String>,
}

fn read_presets(
    contract: &scaffold_core::contract::Contract,
    config_path: &Path,
    root: &Path,
) -> Result<PresetInputs, String> {
    use scaffold_core::presets::{read_listed, refuse_two_directories, unused};
    refuse_two_directories(root).map_err(|e| e.to_string())?;
    let dir = config_path.parent().unwrap_or_else(|| Path::new("."));
    // Named by its path from the root, so `.scaffold/config.pkl` is not just `config.pkl`; a config outside the root by its file name.
    let config_name = config_path.strip_prefix(root).map_or_else(
        |_| {
            config_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        },
        |relative| relative.display().to_string(),
    );
    let listed = contract.presets.clone().unwrap_or_default();
    let hashes = read_listed(dir, &config_name, &listed).map_err(|e| e.to_string())?;
    let unused = unused(dir, &listed);
    Ok(PresetInputs {
        config_name,
        listed,
        hashes,
        unused,
    })
}

/// The notices for options whose default changed and that the config leaves unset: `releaseAutomerge` always, and
/// `dependencyDashboard` when the render includes Renovate's file.
fn changed_default_notices(
    contract: &scaffold_core::contract::Contract,
    config: &Path,
) -> Result<Vec<&'static str>, String> {
    let text = std::fs::read_to_string(config).map_err(|e| format!("{}: {e}", config.display()))?;
    let renovate = contract
        .files
        .iter()
        .any(|f| f.path == scaffold_core::renovate_move::RENDERED);
    Ok([
        scaffold_core::release_automerge::notice_if_unset(&text),
        scaffold_core::dependency_dashboard::notice_if_unset(&text, renovate),
    ]
    .into_iter()
    .flatten()
    .collect())
}

/// `check` on a repository whose own workflow still waits for a workflow by an old name fails with exit 4 too (ADR-0084): nothing
/// else would ever report that it no longer runs.
fn fail_stale_listeners(
    contract: &scaffold_core::contract::Contract,
    config: &str,
    cwd: &Path,
    flags: &Flags,
    io: &mut Io,
) -> Option<i32> {
    if scaffold_core::own_repository::is_package_repository(&flags.root, &resolve(cwd, config)) {
        return None;
    }
    let warnings = scaffold_core::renamed_workflows::warnings(contract, &flags.root);
    if warnings.is_empty() {
        return None;
    }
    io.complain(&format!(
        "check: {} workflow listener(s) wait for an old name:\n  {}",
        warnings.len(),
        warnings.join("\n  ")
    ));
    Some(EXIT_DRIFT)
}

/// `check` on a repository that still has a file the package has moved fails with exit 4, as drift does (ADR-0074). The
/// package's own repository is exempt (ADR-0064).
fn fail_moved(
    contract: &scaffold_core::contract::Contract,
    config: &str,
    cwd: &Path,
    flags: &Flags,
    io: &mut Io,
) -> Result<Option<i32>, String> {
    if scaffold_core::own_repository::is_package_repository(&flags.root, &resolve(cwd, config)) {
        return Ok(None);
    }
    let retired =
        scaffold_core::path_moves::retired(contract, &flags.root).map_err(|e| e.to_string())?;
    if retired.is_empty() {
        return Ok(None);
    }
    let lines: Vec<String> = retired
        .iter()
        .map(|m| format!("  {}", scaffold_core::path_moves::warning(m)))
        .collect();
    io.complain(&format!(
        "check: {} file(s) at a retired path:\n{}",
        retired.len(),
        lines.join("\n")
    ));
    Ok(Some(EXIT_DRIFT))
}

fn run_check(
    contract: &scaffold_core::contract::Contract,
    flags: &Flags,
    presets: &PresetInputs,
    io: &mut Io,
) -> Result<i32, String> {
    use scaffold_core::check::{Reason, check};
    let result = check(contract, &flags.root).map_err(|e| e.to_string())?;
    for path in &presets.listed {
        io.say(&format!("preset {path}"));
    }
    for line in scaffold_core::presets::replaced_jobs(contract) {
        io.say(&line);
    }
    for line in scaffold_core::presets::added_jobs(contract) {
        io.say(&line);
    }
    for line in scaffold_core::presets::removed_jobs(contract) {
        io.say(&line);
    }
    // A broken manifest is the gate's to report; here it only means there is nothing recorded to compare with.
    let recorded = scaffold_core::manifest::read_manifest(&flags.root)
        .map(|m| m.presets)
        .unwrap_or_default();
    for path in scaffold_core::presets::changed(&recorded, &presets.hashes) {
        io.complain(&format!("warning: {path} changed since the last render"));
    }
    for path in &presets.unused {
        io.complain(&format!(
            "warning: {path} is not applied by {}",
            presets.config_name
        ));
    }
    // A manifest written before the package recorded the Builtin behind each file: warn, and under --strict count it as drift.
    let unrecorded = scaffold_core::manifest::read_manifest(&flags.root)
        .map(|m| scaffold_core::attribution::unrecorded(contract, &m))
        .unwrap_or_default();
    if let Some(text) = scaffold_core::attribution::warning(&unrecorded) {
        io.complain(&format!("warning: {text}"));
    }
    // A workflow of the repository's own that runs a Builtin's tool (ADR-0049): a warning, and under --strict a failure.
    let duplicates = scaffold_core::duplicates::warnings(contract, &flags.root);
    for text in &duplicates {
        io.complain(&format!("warning: {text}"));
    }
    // A workflow a recipe moved and the render left behind (#579): a warning, and a failure under --strict or while the manifest records it.
    let moved = scaffold_core::moved::warnings(contract, &flags.root);
    for text in &moved {
        io.complain(&format!("warning: {text}"));
    }
    let stale = scaffold_core::manifest::read_manifest(&flags.root)
        .map(|m| scaffold_core::moved::stale(contract, &flags.root, &m))
        .unwrap_or_default();
    if scaffold_core::moved::fails_check(flags.strict, &stale, &moved) {
        io.complain(&format!(
            "error: {} workflow(s) a recipe moved are still there; run `render`, or delete them",
            moved.len()
        ));
        return Ok(EXIT_DRIFT);
    }
    if result.drift.is_empty() {
        if scaffold_core::attribution::fails_strict(flags.strict, &unrecorded) {
            io.complain("error: --strict: the manifest is missing the Builtin behind some files, so `check` fails");
            return Ok(EXIT_DRIFT);
        }
        if let Some(error) = scaffold_core::duplicates::strict_error(flags.strict, &duplicates) {
            io.complain(&error);
            return Ok(EXIT_DRIFT);
        }
        io.say(&format!(
            "check ok: {} owned file(s) match the render",
            result.checked
        ));
        return Ok(EXIT_OK);
    }
    let lines: Vec<String> = result
        .drift
        .iter()
        .map(|d| {
            let reason = match d.reason {
                Reason::Missing => "missing",
                Reason::Different => "different",
                Reason::Mode => "mode",
            };
            let diff = if d.diff.is_empty() {
                String::new()
            } else {
                format!("\n{}", d.diff)
            };
            format!("  {}: {reason}{diff}", d.path)
        })
        .collect();
    io.complain(&format!(
        "drift in {} of {} owned file(s):\n{}",
        result.drift.len(),
        result.checked,
        lines.join("\n")
    ));
    Ok(EXIT_DRIFT)
}

/// Where a render keeps the manifest: `.pkl-gen/manifest.json` in the package's own repository, `.scaffold/manifest.json`
/// everywhere else (ADR-0062, ADR-0064).
fn manifest_place(root: &Path, config: &Path) -> scaffold_core::manifest::ManifestPlace {
    use scaffold_core::manifest::ManifestPlace;
    if scaffold_core::own_repository::is_package_repository(root, config) {
        ManifestPlace::PklGen
    } else {
        ManifestPlace::Scaffold
    }
}

fn run_render(
    contract: &scaffold_core::contract::Contract,
    flags: &Flags,
    package_version: Option<String>,
    presets: &PresetInputs,
    manifest: scaffold_core::manifest::ManifestPlace,
    io: &mut Io,
) -> Result<i32, String> {
    use scaffold_core::apply::{Kind, Options, apply};
    let keep_retired = manifest != scaffold_core::manifest::ManifestPlace::Scaffold;
    let options = Options {
        manifest,
        keep_retired,
        resume: true,
        ..render_options(flags, package_version, presets)
    };
    // Read before the render: a dry run or a refusal leaves these where they are, so they are warned about (ADR-0074).
    let retired = if keep_retired {
        Vec::new()
    } else {
        scaffold_core::path_moves::retired(contract, &flags.root).map_err(|e| e.to_string())?
    };
    // `render` cannot edit the repository's own workflows, so under `--strict` it refuses before it writes (ADR-0084).
    let listeners = scaffold_core::renamed_workflows::warnings(contract, &flags.root);
    for warning in &listeners {
        io.complain(&format!("warning: {warning}"));
    }
    if flags.strict && !listeners.is_empty() {
        io.complain("refused: --strict and a workflow waits for an old name");
        return Ok(EXIT_REFUSED);
    }
    let report = apply(contract, &flags.root, &options).map_err(|e| e.to_string())?;
    // Under `--strict` a dry run is refused, as it leaves the files where they are; a real render moves them.
    let strict_dry_run = flags.strict && report.dry_run && !retired.is_empty();
    let not_moved = report.dry_run || !report.refusals.is_empty();
    for m in retired.iter().filter(|_| not_moved) {
        io.complain(&format!(
            "warning: {}",
            scaffold_core::path_moves::warning(m)
        ));
    }
    for action in &report.actions {
        io.say(&format!("{:<9} {}", action.kind.name(), action.path));
    }
    if strict_dry_run {
        io.complain("refused: --strict and a file is still at a retired path");
        return Ok(EXIT_REFUSED);
    }
    for warning in &report.warnings {
        io.complain(&format!("warning: {warning}"));
    }
    if !report.refusals.is_empty() {
        let lines: Vec<String> = report.refusals.iter().map(|r| format!("  {r}")).collect();
        io.complain(&format!(
            "refused {} file(s), nothing was written:\n{}",
            report.refusals.len(),
            lines.join("\n")
        ));
        return Ok(if flags.repair { EXIT_OK } else { EXIT_REFUSED });
    }
    for warning in scaffold_core::moved::warnings(contract, &flags.root) {
        io.complain(&format!("warning: {warning}"));
    }
    let count = |kinds: &[Kind]| {
        report
            .actions
            .iter()
            .filter(|a| kinds.contains(&a.kind))
            .count()
    };
    io.say(&if report.dry_run {
        format!(
            "dry run: would write {} file(s), delete {}",
            count(&[Kind::Create, Kind::Update, Kind::Seed]),
            count(&[Kind::Delete])
        )
    } else {
        format!(
            "written {} file(s), deleted {}",
            report.written, report.deleted
        )
    });
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use scaffold_core::workflow_path;

    use super::testutil::{checkout, flags, go, go_env, here, init_answering, package};
    use super::*;

    fn flag_error(items: &[&str]) -> String {
        cli::parse_for_test(items, Path::new("/work"))
            .expect_err("the command line should be refused")
    }

    #[test]
    fn keep_and_overwrite_repeat_and_each_needs_a_path() {
        let f = flags(&["migrate", "--keep", "a", "--keep", "b", "--overwrite", "c"]);
        assert_eq!(f.keep, vec!["a", "b"]);
        assert_eq!(f.overwrite, vec!["c"]);
        let error = flag_error(&["migrate", "--keep"]);
        assert!(
            error.contains("a value is required for '--keep <PATH>'"),
            "{error}"
        );
    }

    #[test]
    fn remove_orphans_belongs_to_migrate_only() {
        assert!(flags(&["migrate", "--remove-orphans"]).remove_orphans);
        assert!(!flags(&["migrate"]).remove_orphans);
        let error = flag_error(&["init", "--remove-orphans"]);
        assert!(error.contains("--remove-orphans"), "{error}");
    }

    #[test]
    fn ignore_duplicate_repeats_and_belongs_to_migrate_only() {
        let f = flags(&[
            "migrate",
            "--ignore-duplicate",
            "a.yml",
            "--ignore-duplicate",
            "b.yml",
        ]);
        assert_eq!(f.ignore_duplicate, vec!["a.yml", "b.yml"]);
        let error = flag_error(&["init", "--ignore-duplicate", "a.yml"]);
        assert!(error.contains("--ignore-duplicate"), "{error}");
    }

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

    #[test]
    fn backlog_takes_its_own_arguments_and_needs_no_config() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("issues.json"),
            r#"[{"number":1,"state":"OPEN"}]"#,
        )
        .unwrap();
        let (code, out, err) = go(
            &["backlog", "render", "--issues", "issues.json"],
            dir.path(),
        );
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(
            out.starts_with("<!-- pantheon-scaffold:backlog -->\n"),
            "{out}"
        );
        assert!(out.contains("## Missing a field (1)"), "{out}");
        let (code, _, err) = go(&["backlog"], dir.path());
        assert_eq!(code, EXIT_USAGE);
        assert!(err.contains("pantheon-scaffold backlog"), "{err}");
    }

    #[test]
    fn backlog_ranks_only_ready_issues_when_a_readiness_field_is_named() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("issues.json"),
            r#"[{"number":1,"state":"OPEN","issueType":{"name":"Task"},"issueFieldValues":{"nodes":[{"field":{"name":"Priority"},"value":"High"},{"field":{"name":"Effort"},"value":"Low"},{"field":{"name":"Readiness"},"value":"Backlog"}]}}]"#,
        )
        .unwrap();
        let args = ["backlog", "render", "--issues", "issues.json"];
        let (code, out, _) = go(&args, dir.path());
        assert_eq!(code, EXIT_OK);
        assert!(out.contains("## High (1)"), "{out}");
        let gated = [&args[..], &["--readiness", "Readiness"]].concat();
        let (code, out, err) = go(&gated, dir.path());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("## Needs review (1)"), "{out}");
        assert!(!out.contains("## High"), "{out}");
    }

    #[test]
    fn backlog_ranks_only_issues_at_a_ready_status_under_the_status_gate() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("issues.json"),
            r#"[{"number":1,"state":"OPEN","issueType":{"name":"Task"},"status":{"name":"Todo","category":{"key":"planned"}},"issueFieldValues":{"nodes":[{"field":{"name":"Priority"},"value":"High"},{"field":{"name":"Effort"},"value":"Low"}]}},{"number":2,"state":"OPEN","issueType":{"name":"Task"},"status":{"name":"Backlog","category":{"key":"backlog"}},"issueFieldValues":{"nodes":[{"field":{"name":"Priority"},"value":"High"},{"field":{"name":"Effort"},"value":"Low"},{"field":{"name":"Readiness"},"value":"Ready"}]}}]"#,
        )
        .unwrap();
        let args = ["backlog", "render", "--issues", "issues.json"];
        let gated = [&args[..], &["--gate", "status"]].concat();
        let (code, out, err) = go(&gated, dir.path());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("## Needs review (1)"), "{out}");
        assert!(out.contains("## High (1)"), "{out}");

        let both = [&gated[..], &["--readiness", "Readiness"]].concat();
        let (code, _, err) = go(&both, dir.path());
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.contains("give --gate or --readiness, not both"),
            "{err}"
        );

        let unknown = [&args[..], &["--gate", "Status"]].concat();
        let (code, _, err) = go(&unknown, dir.path());
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.contains("--gate must be status, not \"Status\""),
            "{err}"
        );
    }

    #[test]
    fn backlog_migrate_status_needs_the_field_it_moves_from() {
        let dir = tempfile::tempdir().unwrap();
        let (code, _, err) = go(&["backlog", "migrate-status"], dir.path());
        assert_eq!(code, EXIT_USAGE);
        assert!(err.contains("--from"), "{err}");
        let (code, out, err) = go(&["backlog", "migrate-status", "--help"], dir.path());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("--apply"), "{out}");
    }

    #[test]
    fn the_defaults() {
        let f = flags(&["render", "x.pkl"]);
        assert_eq!(f.root, PathBuf::from("/work"));
        assert_eq!(f.attempts, 3);
        assert!(
            !(f.dry_run || f.force || f.repair || f.strict || f.no_render || f.include_prereleases)
        );
        assert_eq!(
            (f.url, f.config, f.cache_dir, f.local),
            (None, None, None, vec![])
        );
        let freshness = flags(&["freshness"]);
        assert_eq!((freshness.attempts, freshness.max_age_days), (3, 30));
    }

    #[test]
    fn each_switch_turns_on_only_itself() {
        let render = flags(&[
            "render",
            "x.pkl",
            "--dry-run",
            "--force",
            "--repair",
            "--strict",
        ]);
        assert!(render.dry_run && render.force && render.repair && render.strict);
        assert!(!(render.no_render || render.include_prereleases || render.json));
        assert!(flags(&["contract", "x.pkl", "--json"]).json);
        assert!(flags(&["upgrade", "0.2.0", "--no-render"]).no_render);
        assert!(flags(&["latest", "--include-prereleases"]).include_prereleases);
        let only_force = flags(&["render", "x.pkl", "--force"]);
        assert!(
            !(only_force.dry_run || only_force.repair || only_force.strict),
            "{only_force:?}"
        );
    }

    #[test]
    fn check_latest_and_bulk_choices_reach_their_flags() {
        assert!(flags(&["check", "x.pkl", "--strict"]).strict);
        assert_eq!(flags(&["latest", "--attempts", "4"]).attempts, 4);
        let init_presets = flags(&["init", "--as-presets"]);
        assert!(init_presets.as_presets && !init_presets.accept_builtins);
        let init_accept = flags(&["init", "--accept-builtins"]);
        assert!(init_accept.accept_builtins && !init_accept.as_presets);
        let migrate_presets = flags(&["migrate", "--as-presets"]);
        assert!(migrate_presets.as_presets && !migrate_presets.accept_builtins);
        let migrate_accept = flags(&["migrate", "--accept-builtins"]);
        assert!(migrate_accept.accept_builtins && !migrate_accept.as_presets);
    }

    #[test]
    fn options_with_a_value() {
        let f = flags(&[
            "freshness",
            "--url",
            "http://x/y",
            "--attempts",
            "5",
            "--max-age-days",
            "7",
        ]);
        assert_eq!(
            (f.url.as_deref(), f.attempts, f.max_age_days),
            (Some("http://x/y"), 5, 7)
        );
        let upgrade = flags(&["upgrade", "0.2.0", "--config", "c.pkl"]);
        assert_eq!(upgrade.config.as_deref(), Some("c.pkl"));
    }

    #[test]
    fn paths_are_made_absolute_from_the_working_directory() {
        let f = flags(&[
            "render",
            "x.pkl",
            "--root",
            "sub/../x",
            "--cache-dir",
            "/abs/./c",
            "--allow-local-package",
            "p",
            "--allow-local-package",
            "../q",
        ]);
        assert_eq!(f.root, PathBuf::from("/work/x"));
        assert_eq!(f.cache_dir, Some(PathBuf::from("/abs/c")));
        assert_eq!(f.local, [PathBuf::from("/work/p"), PathBuf::from("/q")]);
    }

    #[test]
    fn a_repeated_scalar_option_keeps_the_last_value() {
        let f = flags(&[
            "render",
            "x.pkl",
            "--root",
            "a",
            "--root",
            "b",
            "--attempts",
            "2",
            "--attempts",
            "4",
        ]);
        assert_eq!(f.root, PathBuf::from("/work/b"));
        assert_eq!(f.attempts, 4);
        let init = flags(&["init", "--ecosystem", "rust", "--ecosystem", "go"]);
        assert_eq!(init.ecosystem, Some(Ecosystem::Go));
    }

    #[cfg(unix)]
    #[test]
    fn a_non_utf8_argument_is_a_usage_error_not_a_panic() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let argv = [OsString::from("render"), OsString::from_vec(vec![0xff])];
        let code = run(&argv, &here(), &mut out, &mut err);
        assert_eq!(code, EXIT_USAGE);
        assert_eq!(String::from_utf8_lossy(&out), "");
        assert!(
            String::from_utf8_lossy(&err).contains("invalid utf-8 sequence"),
            "{}",
            String::from_utf8_lossy(&err)
        );
    }

    #[test]
    fn a_number_option_needs_a_whole_number_of_at_least_one() {
        for flag in ["--attempts", "--max-age-days"] {
            for bad in ["0", "-2", "1.5", "abc", "NaN", "Infinity"] {
                let error = flag_error(&["freshness", flag, bad]);
                assert!(
                    error.contains("needs a whole number of at least 1"),
                    "{flag} {bad:?}: {error}"
                );
            }
            let error = flag_error(&["freshness", flag]);
            assert!(error.contains("a value is required"), "{flag}: {error}");
        }
        let error = flag_error(&["freshness", "--attempts", ""]);
        assert!(
            error.contains("invalid value ''")
                && error.contains("needs a whole number of at least 1"),
            "{error}"
        );
        assert_eq!(flags(&["freshness", "--attempts", " 4 "]).attempts, 4);
        assert_eq!(flags(&["freshness", "--attempts", "2.0"]).attempts, 2);
        assert_eq!(flags(&["freshness", "--attempts", "1e1"]).attempts, 10);
    }

    #[test]
    fn a_value_option_needs_a_value() {
        for items in [
            &["freshness", "--url"][..],
            &["render", "x.pkl", "--root"][..],
            &["render", "x.pkl", "--allow-local-package"][..],
            &["render", "x.pkl", "--cache-dir"][..],
            &["upgrade", "0.2.0", "--config"][..],
        ] {
            let error = flag_error(items);
            assert!(error.contains("a value is required"), "{items:?}: {error}");
        }
    }

    #[test]
    fn an_unknown_option_is_named() {
        let error = flag_error(&["detach", "--dry-run", "--nope"]);
        assert!(
            error.contains("unexpected argument '--nope' found"),
            "{error}"
        );
        let error = flag_error(&["detach", "stray"]);
        assert!(
            error.contains("unexpected argument 'stray' found"),
            "{error}"
        );
    }

    #[test]
    fn the_spec_endpoint_prints_the_usage_spec() {
        let (code, out, err) = go(&["__usage_spec__"], &here());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.starts_with("name pantheon-scaffold\n"), "{out}");
        assert!(out.contains("cmd render"), "{out}");
        assert!(out.contains("cmd skill"), "{out}");
    }

    #[test]
    fn version_prints_the_build_version() {
        assert_eq!(
            go(&["--version"], &here()),
            (EXIT_OK, format!("{VERSION}\n"), String::new())
        );
    }

    #[test]
    fn no_command_or_an_unknown_one_or_a_missing_version_is_a_usage_error() {
        for items in [&[][..], &["nope"], &["upgrade"]] {
            let (code, out, err) = go(items, &here());
            assert_eq!(code, EXIT_USAGE, "{items:?}");
            assert_eq!(out, "", "{items:?}");
            assert!(err.contains("pantheon-scaffold"), "{items:?}: {err}");
        }
    }

    #[test]
    fn a_bad_option_prints_the_message_and_the_usage() {
        let (code, out, err) = go(&["detach", "--nope"], &here());
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
        assert!(err.contains("unexpected argument '--nope' found"), "{err}");
        assert_eq!(go(&["render", "x.pkl", "--url"], &here()).0, EXIT_USAGE);
        assert_eq!(go(&["latest", "--url"], &here()).0, EXIT_USAGE);
        assert_eq!(go(&["render", "x.pkl", "--json"], &here()).0, EXIT_USAGE);
    }

    #[test]
    fn help_is_generated_per_command_and_exits_zero() {
        let (code, out, err) = go(&["--help"], &here());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("Usage: pantheon-scaffold"), "{out}");
        assert!(out.contains("skill"), "{out}");
        let (code, out, err) = go(&["render", "--help"], &here());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("--allow-local-package"), "{out}");
        assert!(out.contains("--root"), "{out}");
    }

    #[test]
    fn malformed_invocations_are_refused_before_the_command_runs() {
        let (code, _, err) = go(&["render", "x.pkl", "--root", "--dry-run"], &here());
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.contains("a value is required for '--root <DIR>'"),
            "{err}"
        );
        let (code, _, err) = go(&["backlog", "render", "--dry-run"], &here());
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.contains("unexpected argument '--dry-run' found"),
            "{err}"
        );
    }

    /// A repository pinned to 0.1.0, for the refusals `upgrade` makes before it reaches for the network.
    fn pinned_repo() -> tempfile::TempDir {
        let repo = tempfile::tempdir().unwrap();
        std::fs::write(
            repo.path().join("scaffold.pkl"),
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0#/Config.pkl\"\n",
        )
        .unwrap();
        std::fs::write(
            repo.path().join(".mise.toml"),
            "[tools]\n\"github:pantheon-org/pantheon-scaffold\" = \"0.1.0\"\n",
        )
        .unwrap();
        repo
    }

    fn upgrade_in(repo: &Path, version: &str, extra: &[&str]) -> (i32, String, String) {
        let root = repo.display().to_string();
        let mut items = vec!["upgrade", version, "--root", root.as_str()];
        items.extend_from_slice(extra);
        // Nothing listens at the release address, so a run that got past the refusals would fail on the download.
        let env = Env {
            release_base: Some("http://127.0.0.1:1".to_owned()),
            ..Env::default()
        };
        go_env(&items, &env, &here())
    }

    #[test]
    fn upgrade_refuses_a_version_that_is_not_a_version() {
        let repo = pinned_repo();
        let (code, out, err) = upgrade_in(repo.path(), "banana", &[]);
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (EXIT_ERROR, "", "\"banana\" is not a version\n")
        );
    }

    #[test]
    fn upgrade_to_the_version_already_pinned_is_an_error() {
        let repo = pinned_repo();
        let (code, _, err) = upgrade_in(repo.path(), "0.1.0", &[]);
        assert_eq!((code, err.as_str()), (EXIT_ERROR, "already at 0.1.0\n"));
        assert_eq!(
            upgrade_in(repo.path(), "v0.1.0", &[]).2,
            "already at 0.1.0\n"
        );
    }

    #[test]
    fn upgrade_to_an_older_version_needs_force() {
        let repo = pinned_repo();
        let (code, _, err) = upgrade_in(repo.path(), "0.0.9", &[]);
        assert_eq!(code, EXIT_ERROR);
        assert_eq!(
            err,
            "0.0.9 is older than 0.1.0, which is pinned now (use --force to go back)\n"
        );
        // With --force it gets past the refusal and fails on the download instead.
        let (code, _, err) = upgrade_in(repo.path(), "0.0.9", &["--force"]);
        assert_eq!(code, EXIT_ERROR);
        // The config of this repository cannot be evaluated, which is said before the download (ADR-0074).
        assert!(
            err.contains("could not fetch http://127.0.0.1:1/v0.0.9/checksums.txt: "),
            "{err}"
        );
    }

    #[test]
    fn upgrade_needs_a_version_and_knows_its_options() {
        let (code, out, err) = go(&["upgrade"], &here());
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
        assert!(err.contains("required arguments"), "{err}");
        let (code, _, err) = go(&["upgrade", "0.2.0", "--nope"], &here());
        assert_eq!(code, EXIT_USAGE);
        assert!(err.contains("unexpected argument '--nope' found"), "{err}");
    }

    #[test]
    fn check_is_the_only_command_that_runs_the_gate_in_check_mode() {
        use scaffold_core::preflight::Mode;
        assert!(mode_for("check") == Mode::Check);
        assert!(mode_for("render") == Mode::Render);
        assert!(mode_for("contract") == Mode::Render);
    }

    fn preset_inputs(pairs: &[(&str, &str)]) -> PresetInputs {
        PresetInputs {
            config_name: "scaffold.pkl".into(),
            listed: pairs.iter().map(|(p, _)| (*p).to_owned()).collect(),
            hashes: pairs
                .iter()
                .map(|(p, h)| ((*p).to_owned(), (*h).to_owned()))
                .collect(),
            unused: Vec::new(),
        }
    }

    #[test]
    fn the_render_options_come_from_the_flags_and_carry_the_preset_hashes() {
        let o = render_options(
            &flags(&["render", "x.pkl", "--force", "--dry-run", "--repair"]),
            Some("1.2.3".into()),
            &preset_inputs(&[("presets/a.pkl", "h1")]),
        );
        assert!(o.force && o.dry_run && o.repair);
        assert_eq!(o.package_version.as_deref(), Some("1.2.3"));
        assert_eq!(o.presets.len(), 1);
        assert_eq!(o.presets["presets/a.pkl"], "h1");
        let o = render_options(&flags(&["render", "x.pkl"]), None, &preset_inputs(&[]));
        assert!(!(o.force || o.dry_run || o.repair));
        assert_eq!(o.package_version, None);
        assert!(o.presets.is_empty());
    }

    fn minimal() -> String {
        checkout()
            .join("crates/scaffold-package-tests/fixtures/minimal/scaffold.pkl")
            .display()
            .to_string()
    }

    fn with_repo(command: &str, extra: &[&str], repo: &Path) -> (i32, String, String) {
        let (config, package, root) = (minimal(), package(), repo.display().to_string());
        let mut items = vec![
            command,
            config.as_str(),
            "--root",
            root.as_str(),
            "--allow-local-package",
            package.as_str(),
        ];
        items.extend_from_slice(extra);
        go(&items, &here())
    }

    /// A project that applies one Preset (listed, not imported: the runner cares only that it is listed) and has one other file
    /// under presets/ that nothing applies when `with_unused` is set.
    fn preset_project(with_unused: bool) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("the test setup works");
        let package = package();
        std::fs::create_dir_all(dir.path().join(".scaffold/presets"))
            .expect("the test setup works");
        std::fs::write(
            dir.path().join(".scaffold/config.pkl"),
            format!(
                "amends \"{package}/Config.pkl\"\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; releaseAutomerge = \"always\" }}\npresets {{ \"presets/ci.pkl\" }}\nfiles {{ [\"a.txt\"] = new {{ content = \"one\\n\" }} }}\n"
            ),
        )
        .expect("the test setup works");
        std::fs::write(dir.path().join(".scaffold/presets/ci.pkl"), "// a preset\n")
            .expect("the test setup works");
        if with_unused {
            std::fs::write(
                dir.path().join(".scaffold/presets/forgotten.pkl"),
                "// nothing applies me\n",
            )
            .expect("the test setup works");
        }
        dir
    }

    fn in_project(command: &str, extra: &[&str], dir: &Path) -> (i32, String, String) {
        let (config, package, root) = (
            dir.join(".scaffold/config.pkl").display().to_string(),
            package(),
            dir.display().to_string(),
        );
        let mut items = vec![
            command,
            config.as_str(),
            "--root",
            root.as_str(),
            "--allow-local-package",
            package.as_str(),
        ];
        items.extend_from_slice(extra);
        go(&items, &here())
    }

    #[test]
    fn render_records_the_listed_presets_with_their_hashes_in_the_manifest() {
        let project = preset_project(false);
        let (code, _, err) = in_project("render", &[], project.path());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        let manifest =
            scaffold_core::manifest::read_manifest(project.path()).expect("the test setup works");
        assert_eq!(
            manifest.presets.into_iter().collect::<Vec<_>>(),
            [(
                "presets/ci.pkl".to_owned(),
                scaffold_core::manifest::sha256("// a preset\n")
            )]
        );
    }

    #[test]
    fn a_listed_preset_that_is_missing_stops_render_and_check_before_anything_is_written() {
        let project = preset_project(false);
        std::fs::remove_file(project.path().join(".scaffold/presets/ci.pkl"))
            .expect("the test setup works");
        for command in ["render", "check"] {
            let (code, out, err) = in_project(command, &[], project.path());
            assert_eq!(
                (code, out.as_str(), err.as_str()),
                (
                    EXIT_ERROR,
                    "",
                    "preset presets/ci.pkl is listed by .scaffold/config.pkl but the file does not exist\n"
                ),
                "{command}"
            );
        }
        assert!(!project.path().join("a.txt").exists());
        assert!(!project.path().join(".scaffold/manifest.json").exists());
    }

    #[test]
    fn check_lists_the_presets_it_applies_in_order_before_its_verdict() {
        let project = preset_project(false);
        in_project("render", &[], project.path());
        assert_eq!(
            in_project("check", &[], project.path()),
            (
                EXIT_OK,
                "preset presets/ci.pkl\ncheck ok: 1 owned file(s) match the render\n".to_owned(),
                String::new()
            )
        );
    }

    #[test]
    fn check_warns_about_a_file_in_presets_that_nothing_applies_but_still_passes() {
        let project = preset_project(true);
        in_project("render", &[], project.path());
        let (code, out, err) = in_project("check", &[], project.path());
        assert_eq!(code, EXIT_OK);
        assert!(out.contains("preset presets/ci.pkl\n"), "{out}");
        assert_eq!(
            err,
            "warning: presets/forgotten.pkl is not applied by .scaffold/config.pkl\n"
        );
    }

    #[test]
    fn check_warns_about_a_skill_the_repository_ships_while_skills_is_off_and_still_passes() {
        let dir = tempfile::tempdir().expect("the test setup works");
        std::fs::create_dir_all(dir.path().join(".scaffold")).expect("the test setup works");
        std::fs::write(
            dir.path().join(".scaffold/config.pkl"),
            format!(
                "amends \"{}/Config.pkl\"\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; skills = false }}\n",
                package()
            ),
        )
        .expect("the test setup works");
        std::fs::create_dir_all(dir.path().join("skills/x")).expect("the test setup works");
        std::fs::write(dir.path().join("skills/x/SKILL.md"), "---\nname: x\n---\n")
            .expect("the test setup works");
        in_project("render", &[], dir.path());
        let (code, _, err) = in_project("check", &[], dir.path());
        assert_eq!(code, EXIT_OK);
        assert!(
            err.starts_with("warning: skills/x/SKILL.md is an agent skill this repository ships")
                && err.contains("`skills = true` and `skillName = \"x\"`"),
            "{err}"
        );
    }

    #[test]
    fn check_warns_about_a_preset_that_changed_since_the_last_render_and_still_passes() {
        let project = preset_project(false);
        in_project("render", &[], project.path());
        std::fs::write(
            project.path().join(".scaffold/presets/ci.pkl"),
            "// edited\n",
        )
        .expect("the test setup works");
        let (code, _, err) = in_project("check", &[], project.path());
        assert_eq!(code, EXIT_OK);
        assert_eq!(
            err,
            "warning: presets/ci.pkl changed since the last render\n"
        );
    }

    #[test]
    fn check_says_nothing_about_a_preset_when_the_last_render_recorded_none() {
        let project = preset_project(false);
        let manifest = project.path().join(".scaffold/manifest.json");
        in_project("render", &[], project.path());
        let text = std::fs::read_to_string(&manifest).expect("the test setup works");
        let without = scaffold_core::manifest::parse_manifest(&text).map(|mut m| {
            m.presets.clear();
            scaffold_core::manifest::serialise_manifest(&m)
        });
        std::fs::write(&manifest, without.expect("the test setup works"))
            .expect("the test setup works");
        std::fs::write(
            project.path().join(".scaffold/presets/ci.pkl"),
            "// edited\n",
        )
        .expect("the test setup works");
        let (code, _, err) = in_project("check", &[], project.path());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
    }

    #[test]
    fn check_lists_the_presets_and_still_reports_drift() {
        let project = preset_project(false);
        in_project("render", &[], project.path());
        std::fs::write(project.path().join("a.txt"), "edited\n").expect("the test setup works");
        let (code, out, err) = in_project("check", &[], project.path());
        assert_eq!(code, EXIT_DRIFT);
        assert_eq!(out, "preset presets/ci.pkl\n");
        assert!(err.starts_with("drift in 1 of 1 owned file(s):"), "{err}");
    }

    // `init`, against the package in this checkout (no release, no attestation).
    fn init_in(dir: &Path, extra: &[&str]) -> (i32, String, String) {
        let (package, root) = (package(), dir.display().to_string());
        let mut items = vec![
            "init",
            "--root",
            root.as_str(),
            "--allow-local-package",
            package.as_str(),
        ];
        items.extend_from_slice(extra);
        go(&items, &here())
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
    fn someone_is_asked_only_with_both_ends_at_a_terminal() {
        assert!(someone_to_ask(true, true).is_some());
        for (stdin, stdout) in [(true, false), (false, true), (false, false)] {
            assert!(someone_to_ask(stdin, stdout).is_none(), "{stdin} {stdout}");
        }
    }

    #[test]
    fn migrate_shows_the_report_only_after_a_write_that_turned_telemetry_on() {
        let migrate = |extra: &[&str]| {
            let dir = tempfile::tempdir().expect("a folder");
            let (package, root) = (package(), dir.path().display().to_string());
            let mut items = vec![
                "migrate",
                "--root",
                root.as_str(),
                "--allow-local-package",
                package.as_str(),
            ];
            items.extend_from_slice(extra);
            let (code, out, err) = go(&items, &here());
            assert_eq!(code, EXIT_OK, "{err}");
            out.contains("telemetry is on.")
        };
        assert!(migrate(&["--write", "--telemetry"]));
        assert!(!migrate(&["--telemetry"]));
        assert!(!migrate(&["--write", "--no-telemetry"]));
        assert!(!migrate(&["--write"]));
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
    fn an_upgraded_config_that_never_answered_is_told_about_telemetry() {
        let dir = tempfile::tempdir().expect("a folder");
        let config = dir.path().join("scaffold.pkl");
        let said = || {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            say_telemetry_notice(
                &config,
                &mut Io {
                    out: &mut out,
                    err: &mut err,
                },
            );
            String::from_utf8(out).expect("utf-8")
        };
        assert_eq!(said(), "");
        std::fs::write(&config, "options {\n}\n").expect("write");
        assert!(said().contains("`telemetry = true` or `telemetry = false`"));
        std::fs::write(&config, "options {\n  telemetry = false\n}\n").expect("write");
        assert_eq!(said(), "");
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

    #[test]
    fn init_reads_its_options() {
        let f = flags(&[
            "init",
            "--ecosystem",
            "rust",
            "--toolchain",
            "1.96.1",
            "--package-version",
            "0.2.0",
            "--crate-name",
            "c",
            "--skill-name",
            "s",
            "--write",
            "--binary",
            "--skills",
        ]);
        assert_eq!(f.ecosystem, Some(Ecosystem::Rust));
        assert_eq!(f.toolchain.as_deref(), Some("1.96.1"));
        assert_eq!(f.package_version.as_deref(), Some("0.2.0"));
        assert_eq!(f.crate_name.as_deref(), Some("c"));
        assert_eq!(f.skill_name.as_deref(), Some("s"));
        assert!(f.write && f.binary && f.skills);
        let d = flags(&["init"]);
        assert!(!(d.write || d.binary || d.skills));
        assert_eq!(
            (
                d.ecosystem,
                d.toolchain,
                d.package_version,
                d.crate_name,
                d.skill_name
            ),
            (None, None, None, None, None)
        );
        for option in [
            "--ecosystem",
            "--toolchain",
            "--package-version",
            "--crate-name",
            "--skill-name",
        ] {
            let error = flag_error(&["init", option]);
            assert!(error.contains("a value is required"), "{option}: {error}");
        }
    }

    #[test]
    fn the_ecosystem_is_rust_typescript_python_or_go_and_nothing_else() {
        for (name, ecosystem) in [
            ("rust", Ecosystem::Rust),
            ("typescript", Ecosystem::TypeScript),
            ("python", Ecosystem::Python),
            ("go", Ecosystem::Go),
        ] {
            assert_eq!(
                flags(&["init", "--ecosystem", name]).ecosystem,
                Some(ecosystem)
            );
        }
        let error = flag_error(&["init", "--ecosystem", "elixir"]);
        assert!(
            error.contains("--ecosystem must be rust, typescript, python or go, not \"elixir\""),
            "{error}"
        );
    }

    #[test]
    fn the_composite_action_and_the_ignored_dependencies_are_read_and_the_ignores_can_be_repeated()
    {
        let f = flags(&[
            "init",
            "--composite-action",
            "--git-dependency-ignore",
            "a",
            "--git-dependency-ignore",
            "b",
        ]);
        assert!(f.composite_action);
        assert_eq!(f.git_dependency_ignore, ["a", "b"]);
        let d = flags(&["init"]);
        assert!(!d.composite_action && d.git_dependency_ignore.is_empty());
        let error = flag_error(&["init", "--git-dependency-ignore"]);
        assert!(error.contains("a value is required"), "{error}");
    }

    #[test]
    fn features_takes_default_or_all_and_the_last_one_given_wins() {
        assert!(flags(&["init", "--features", "all"]).features_all);
        assert!(!flags(&["init", "--features", "default"]).features_all);
        assert!(!flags(&["init"]).features_all);
        assert!(!flags(&["init", "--features", "all", "--features", "default"]).features_all);
        assert!(flags(&["init", "--features", "default", "--features", "all"]).features_all);
    }

    #[test]
    fn features_refuses_anything_else_and_says_it_is_not_cargos_list() {
        let bad = |value: &str| {
            format!(
                "--features must be default or all (the package's features option, not a list of cargo features), not {value:?}"
            )
        };
        assert!(flag_error(&["init", "--features", "foo,bar"]).contains(&bad("foo,bar")));
        assert!(flag_error(&["init", "--features", "All"]).contains(&bad("All")));
        assert!(
            flag_error(&["init", "--features", "all", "--features", "other"])
                .contains(&bad("other"))
        );
        assert!(flag_error(&["init", "--features"]).contains("a value is required"));
        assert!(flag_error(&["init", "--features", ""]).contains(&bad("")));
    }

    #[test]
    fn init_defaults_to_typescript_and_only_the_rust_ecosystem_needs_a_toolchain() {
        let dir = tempfile::tempdir().expect("a directory");
        let (code, out, err) = init_in(dir.path(), &[]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("ecosystem = \"typescript\""), "{out}");
        assert!(!out.contains("rust-toolchain.toml"), "{out}");
        assert!(!out.contains("rust-ci.yml"), "{out}");

        let (code, out, err) = init_in(dir.path(), &["--ecosystem", "rust"]);
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
        assert!(
            err.starts_with(
                "init needs --toolchain with --ecosystem rust, for example --toolchain 1.96.1"
            ),
            "{err}"
        );
        let (code, _, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--binary"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.starts_with("--binary needs --crate-name"), "{err}");
        assert!(!dir.path().join("scaffold.pkl").exists());
    }

    #[test]
    fn init_is_a_dry_run_unless_told_to_write_and_shows_the_config_and_the_files() {
        let dir = tempfile::tempdir().expect("a directory");
        let (code, out, err) = init_in(dir.path(), &["--toolchain", "1.96.1"]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(
            out.starts_with(
                ".scaffold/config.pkl would be written:\n// Written by `pantheon-scaffold init`."
            ),
            "{out}"
        );
        assert!(out.contains("\ncreate    .mise.toml\n"), "{out}");
        assert!(out.contains("\nseed      mise.toml\n"), "{out}");
        assert!(out.contains("\nseed      hk.pkl\n"), "{out}");
        assert!(
            out.trim_end()
                .ends_with("Run again with --write to write them."),
            "{out}"
        );
        assert!(
            out.contains("dry run: init would write .scaffold/config.pkl and "),
            "{out}"
        );
        assert_eq!(
            std::fs::read_dir(dir.path()).expect("a listing").count(),
            0,
            "a dry run writes nothing"
        );
    }

    #[test]
    fn init_with_write_creates_the_config_and_the_files_and_check_then_passes() {
        let dir = tempfile::tempdir().expect("a directory");
        let (code, out, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--write"]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.contains("create    .mise.toml\n"), "{out}");
        assert!(out.contains("seed      mise.toml\n"), "{out}");
        assert!(
            out.trim_end()
                .ends_with("Next: run mise lock, then commit."),
            "{out}"
        );
        assert!(
            out.contains("init: wrote .scaffold/config.pkl and "),
            "{out}"
        );
        for file in [
            ".scaffold/config.pkl",
            ".mise.toml",
            "mise.toml",
            "rust-toolchain.toml",
            ".scaffold/manifest.json",
            workflow_path!("ci-testing.yml"),
        ] {
            assert!(dir.path().join(file).exists(), "{file}");
        }
        let (code, out, _) = in_project("check", &[], dir.path());
        assert_eq!(code, EXIT_OK, "{out}");
        let (code, out, _) = in_project("render", &[], dir.path());
        assert_eq!(code, EXIT_OK);
        assert!(out.ends_with("written 0 file(s), deleted 0\n"), "{out}");
    }

    #[test]
    fn init_never_overwrites_a_scaffold_pkl() {
        let dir = tempfile::tempdir().expect("a directory");
        std::fs::write(dir.path().join("scaffold.pkl"), "mine\n").expect("a file");
        let (code, out, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--write"]);
        assert_eq!((code, out.as_str()), (EXIT_REFUSED, ""));
        assert!(err.starts_with("scaffold.pkl already exists in "), "{err}");
        assert!(err.contains("init writes it once"), "{err}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("scaffold.pkl")).expect("the file"),
            "mine\n"
        );
        assert!(!dir.path().join("mise.toml").exists());
        assert!(!dir.path().join(".mise.toml").exists());
    }

    #[test]
    fn init_that_would_overwrite_a_file_is_refused_and_writes_nothing_not_even_the_config() {
        let dir = tempfile::tempdir().expect("a directory");
        std::fs::write(dir.path().join(".gitignore"), "target/\n").expect("a file");
        for extra in [
            vec!["--toolchain", "1.96.1"],
            vec!["--toolchain", "1.96.1", "--write"],
        ] {
            let (code, _, err) = init_in(dir.path(), &extra);
            assert_eq!(code, EXIT_REFUSED, "{extra:?}");
            assert!(err.starts_with("refused 1 file(s), nothing was written:\n  .gitignore: already exists and differs"), "{err}");
        }
        assert!(!dir.path().join("scaffold.pkl").exists());
        assert!(!dir.path().join("mise.toml").exists());
        assert!(!dir.path().join(".mise.toml").exists());
    }

    #[test]
    fn init_that_fails_after_writing_the_config_takes_it_back() {
        let dir = tempfile::tempdir().expect("a directory");
        // A render that is held by another process: the plan passes, the real write cannot take the lock.
        std::fs::create_dir_all(dir.path().join(".pkl-gen")).expect("a directory");
        std::fs::write(
            dir.path().join(".pkl-gen/lock"),
            format!(
                "{{\"pid\":{},\"started\":\"{}\"}}",
                std::process::id(),
                time::OffsetDateTime::now_utc()
                    .format(&time::format_description::well_known::Rfc3339)
                    .expect("a time")
            ),
        )
        .expect("a lock");
        let (code, _, err) = init_in(dir.path(), &["--toolchain", "1.96.1", "--write"]);
        assert_eq!(code, EXIT_ERROR, "{err}");
        assert!(err.contains(".pkl-gen/lock is held"), "{err}");
        assert!(!dir.path().join("scaffold.pkl").exists());
    }

    #[test]
    fn contract_reports_what_the_config_holds() {
        let (config, package) = (minimal(), package());
        let (code, out, err) = go(
            &["contract", &config, "--allow-local-package", &package],
            &checkout(),
        );
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (
                EXIT_OK,
                "contract ok: 4 files, 1 pins, escape hatch 0 of 4 constructs\n",
                ""
            )
        );
    }

    #[test]
    fn contract_json_prints_the_contract_and_the_flag_means_nothing_to_other_commands() {
        let (config, package) = (minimal(), package());
        let (code, out, err) = go(
            &[
                "contract",
                &config,
                "--json",
                "--allow-local-package",
                &package,
            ],
            &checkout(),
        );
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON document");
        assert_eq!(json["schemaVersion"], 4);
        assert_eq!(json["files"].as_array().map(Vec::len), Some(4));
        // `render --json` is a usage error now: a flag belongs to the command that declares it.
        let repo = tempfile::tempdir().unwrap();
        let (code, out, err) = with_repo("render", &["--json"], repo.path());
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
        assert!(err.contains("unexpected argument '--json' found"), "{err}");
        assert!(!repo.path().join("rust-toolchain.toml").exists());
    }

    #[test]
    fn a_config_that_does_not_exist_is_an_error() {
        let (code, out, err) = go(&["contract", "/no/such/scaffold.pkl"], &checkout());
        assert_eq!((code, out.as_str()), (EXIT_ERROR, ""));
        assert!(err.starts_with("pkl eval failed (exit 1)"), "{err}");
    }

    #[test]
    fn render_then_render_again_then_check() {
        let repo = tempfile::tempdir().unwrap();
        let (code, out, err) = with_repo("render", &[], repo.path());
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert_eq!(
            out,
            "create    .github/scripts/hello.sh\ncreate    .github/workflows/hello.yml\nexternal  mise.lock\ncreate    rust-toolchain.toml\nwritten 3 file(s), deleted 0\n"
        );
        let (code, out, _) = with_repo("render", &[], repo.path());
        assert_eq!(code, EXIT_OK);
        assert!(
            out.starts_with("unchanged .github/scripts/hello.sh\n"),
            "{out}"
        );
        assert!(out.ends_with("written 0 file(s), deleted 0\n"), "{out}");
        assert_eq!(
            with_repo("check", &[], repo.path()),
            (
                EXIT_OK,
                "check ok: 3 owned file(s) match the render\n".to_owned(),
                String::new()
            )
        );
    }

    #[test]
    fn render_warns_when_renovate_renders_and_dependency_dashboard_is_unset() {
        let package = package();
        let make = |dir: &Path, extra: &str| {
            let config = dir.join(".scaffold.pkl");
            std::fs::write(
                &config,
                format!(
                    "amends \"{package}/Config.pkl\"\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; releaseAutomerge = \"variable\"{extra} }}\n\nfiles {{ [\".github/renovate.json5\"] = new {{ content = \"{{}}\\n\" }} }}\n"
                ),
            )
            .unwrap();
            config.display().to_string()
        };
        let render = |extra: &str, strict: bool| {
            let repo = tempfile::tempdir().unwrap();
            let config = make(repo.path(), extra);
            let root = repo.path().display().to_string();
            let mut args = vec![
                "render".to_owned(),
                config,
                "--root".to_owned(),
                root,
                "--allow-local-package".to_owned(),
                package.clone(),
            ];
            if strict {
                args.push("--strict".to_owned());
            }
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let (code, _, err) = go(&args, &here());
            let written = repo.path().join(".github/renovate.json5").exists();
            (code, err, written)
        };
        assert_eq!(
            render("", false),
            (
                EXIT_OK,
                format!("warning: {}\n", scaffold_core::dependency_dashboard::NOTICE),
                true
            )
        );
        assert_eq!(
            render("", true),
            (
                EXIT_REFUSED,
                format!(
                    "refused, nothing was written:\n  {} (--strict)\n",
                    scaffold_core::dependency_dashboard::NOTICE
                ),
                false
            )
        );
        assert_eq!(
            render("; dependencyDashboard = false", true),
            (EXIT_OK, String::new(), true)
        );
    }

    #[test]
    fn render_warns_when_release_automerge_is_unset_and_strict_refuses_before_writing() {
        let package = package();
        let make = |dir: &Path| {
            let config = dir.join(".scaffold.pkl");
            std::fs::write(
                &config,
                format!(
                    "amends \"{package}/Config.pkl\"\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\" }}\n\nfiles {{ [\"a.txt\"] = new {{ content = \"one\\n\" }} }}\n"
                ),
            )
            .unwrap();
            config.display().to_string()
        };
        let repo = tempfile::tempdir().unwrap();
        let config = make(repo.path());
        let root = repo.path().display().to_string();
        let args = [
            "render",
            config.as_str(),
            "--root",
            root.as_str(),
            "--allow-local-package",
            package.as_str(),
        ];
        let (code, out, err) = go(&args, &here());
        assert_eq!(code, EXIT_OK, "{err}");
        assert!(out.contains("written 1 file(s)"), "{out}");
        assert_eq!(
            err,
            format!("warning: {}\n", scaffold_core::release_automerge::NOTICE)
        );
        assert!(repo.path().join("a.txt").exists());

        let strict_repo = tempfile::tempdir().unwrap();
        let strict_config = make(strict_repo.path());
        let strict_root = strict_repo.path().display().to_string();
        let strict_args = [
            "render",
            strict_config.as_str(),
            "--root",
            strict_root.as_str(),
            "--allow-local-package",
            package.as_str(),
            "--strict",
        ];
        let (code, out, err) = go(&strict_args, &here());
        assert_eq!((code, out.as_str()), (EXIT_REFUSED, ""));
        assert_eq!(
            err,
            format!(
                "refused, nothing was written:\n  {} (--strict)\n",
                scaffold_core::release_automerge::NOTICE
            )
        );
        assert!(!strict_repo.path().join("a.txt").exists());
        assert!(!strict_repo.path().join(".pkl-gen").exists());
    }

    #[test]
    fn render_on_the_index_path_warns_about_a_new_executable_and_strict_refuses_before_writing() {
        let package = package();
        let git = |dir: &Path, args: &[&str]| {
            let status = std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .env_remove("GIT_DIR")
                .status()
                .expect("git runs");
            assert!(status.success(), "git {args:?}");
        };
        let run = |extra: &[&str]| {
            let repo = tempfile::tempdir().unwrap();
            git(repo.path(), &["init", "-q"]);
            git(repo.path(), &["config", "core.fileMode", "false"]);
            let config = repo.path().join(".scaffold.pkl");
            std::fs::write(
                &config,
                format!(
                    "amends \"{package}/Config.pkl\"\n\noptions {{ ecosystem = \"rust\"; toolchain = \"1.96.1\"; releaseAutomerge = \"always\" }}\n\nfiles {{ [\"run.sh\"] = new {{ content = \"#!/bin/sh\\n\"; executable = true }} }}\n"
                ),
            )
            .unwrap();
            let (config, root) = (
                config.display().to_string(),
                repo.path().display().to_string(),
            );
            let mut items = vec![
                "render",
                config.as_str(),
                "--root",
                root.as_str(),
                "--allow-local-package",
                package.as_str(),
            ];
            items.extend_from_slice(extra);
            let (code, _out, err) = go(&items, &here());
            (code, err, repo.path().join("run.sh").exists())
        };
        let expected = "warning: run.sh: the render wants it executable and git does not track it yet: after the render, run `git add --chmod=+x run.sh`";
        let (code, err, written) = run(&[]);
        assert_eq!(code, EXIT_OK, "{err}");
        assert!(err.contains(expected), "{err}");
        assert!(written);
        let (code, err, written) = run(&["--strict"]);
        assert_eq!(code, EXIT_REFUSED, "{err}");
        assert!(err.contains("run.sh: the render wants it executable and git does not track it yet: after the render, run `git add --chmod=+x run.sh` (--strict)"), "{err}");
        assert!(!written);
    }

    #[test]
    fn check_reports_a_hand_edit_as_drift_and_render_refuses_it() {
        let repo = tempfile::tempdir().unwrap();
        with_repo("render", &[], repo.path());
        std::fs::write(repo.path().join("rust-toolchain.toml"), "edited\n").unwrap();
        let (code, out, err) = with_repo("check", &[], repo.path());
        assert_eq!((code, out.as_str()), (EXIT_DRIFT, ""));
        assert!(err.starts_with("drift in 1 of 3 owned file(s):\n  rust-toolchain.toml: different\n    line 1 on disk:  edited\n"), "{err}");
        std::fs::remove_file(repo.path().join(".github/scripts/hello.sh")).unwrap();
        assert!(with_repo("check", &[], repo.path()).2.contains("drift in 2 of 3 owned file(s):\n  .github/scripts/hello.sh: missing\n  rust-toolchain.toml: different"));
        let (code, _, err) = with_repo("render", &[], repo.path());
        assert_eq!(code, EXIT_REFUSED);
        assert!(
            err.starts_with(
                "refused 1 file(s), nothing was written:\n  rust-toolchain.toml: was edited by hand"
            ),
            "{err}"
        );
    }

    #[test]
    fn a_mode_difference_is_drift_too() {
        use std::os::unix::fs::PermissionsExt;
        let repo = tempfile::tempdir().unwrap();
        with_repo("render", &[], repo.path());
        std::fs::set_permissions(
            repo.path().join(".github/scripts/hello.sh"),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        let err = with_repo("check", &[], repo.path()).2;
        assert!(
            err.contains(
                "  .github/scripts/hello.sh: mode\n    expected executable, found not executable"
            ),
            "{err}"
        );
    }

    #[test]
    fn a_dry_run_says_what_it_would_do_and_writes_nothing() {
        let repo = tempfile::tempdir().unwrap();
        let (code, out, _) = with_repo("render", &["--dry-run"], repo.path());
        assert_eq!(code, EXIT_OK);
        assert!(
            out.ends_with("dry run: would write 3 file(s), delete 0\n"),
            "{out}"
        );
        assert!(!repo.path().join(".pkl-gen").exists());
    }

    #[test]
    fn repair_lists_what_it_left_out_and_still_exits_ok() {
        let repo = tempfile::tempdir().unwrap();
        with_repo("render", &[], repo.path());
        std::fs::write(repo.path().join("rust-toolchain.toml"), "edited\n").unwrap();
        let (code, _, err) = with_repo("render", &["--repair"], repo.path());
        assert_eq!(code, EXIT_OK);
        assert!(
            err.contains(
                "rust-toolchain.toml: differs from the render, left out of the repaired manifest"
            ),
            "{err}"
        );
    }

    #[test]
    fn a_broken_manifest_is_an_error_that_points_at_repair() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".pkl-gen")).unwrap();
        std::fs::write(repo.path().join(".pkl-gen/manifest.json"), "{").unwrap();
        let (code, _, err) = with_repo("render", &[], repo.path());
        assert_eq!(code, EXIT_ERROR);
        assert!(err.contains("--repair"), "{err}");
    }

    #[test]
    fn the_environment_is_read_from_the_process() {
        // A child copy of this test binary gets the variables, so no other test sees them.
        let run_child = |vars: &[(&str, &str)]| {
            let mut command = std::process::Command::new(std::env::current_exe().unwrap());
            command
                .args([
                    "tests::child_reads_the_environment",
                    "--exact",
                    "--include-ignored",
                    "--nocapture",
                ])
                .env_remove("GITHUB_TOKEN")
                .env_remove("GH_TOKEN")
                .env_remove("PANTHEON_SCAFFOLD_FRESHNESS_URL")
                .env_remove("PANTHEON_SCAFFOLD_KNOWN_BAD_URL")
                .env_remove("PANTHEON_SCAFFOLD_RELEASE_BASE");
            for (name, value) in vars {
                command.env(name, value);
            }
            let output = command.output().unwrap();
            String::from_utf8_lossy(&output.stdout).into_owned()
        };
        let all = run_child(&[
            ("PANTHEON_SCAFFOLD_FRESHNESS_URL", "http://fresh"),
            ("PANTHEON_SCAFFOLD_KNOWN_BAD_URL", "http://bad"),
            ("GITHUB_TOKEN", "from-github"),
            ("GH_TOKEN", "from-gh"),
            ("PANTHEON_SCAFFOLD_RELEASE_BASE", "http://release"),
        ]);
        assert!(
            all.contains("ENV freshness=Some(\"http://fresh\") known_bad=Some(\"http://bad\") token=Some(\"from-github\") release=Some(\"http://release\")"),
            "{all}"
        );
        let gh_only = run_child(&[("GH_TOKEN", "from-gh")]);
        assert!(
            gh_only
                .contains("ENV freshness=None known_bad=None token=Some(\"from-gh\") release=None"),
            "{gh_only}"
        );
        assert!(
            run_child(&[]).contains("ENV freshness=None known_bad=None token=None release=None")
        );
    }

    #[test]
    #[ignore = "run only by the test above, in a child process"]
    fn child_reads_the_environment() {
        let env = Env::from_process();
        println!(
            "ENV freshness={:?} known_bad={:?} token={:?} release={:?}",
            env.freshness_url, env.known_bad_url, env.github_token, env.release_base
        );
    }

    #[test]
    fn the_token_comes_from_github_token_then_gh_token() {
        let some = |v: &str| Some(v.to_owned());
        assert_eq!(github_token(some("a"), some("b")).as_deref(), Some("a"));
        assert_eq!(github_token(None, some("b")).as_deref(), Some("b"));
        assert_eq!(github_token(some(""), some("b")).as_deref(), Some(""));
        assert_eq!(github_token(None, None), None);
    }
}
