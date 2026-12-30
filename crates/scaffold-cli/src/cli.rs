//! The runner's CLI definition in `usage-rs`: one typed declaration for parsing, help and the exported usage spec.

use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use scaffold_core::backlog::{Action, GateName};
use usage_rs::{Args, Cli, Subcommands};

use crate::Flags;
use crate::VERSION;
use crate::skill::SkillArgs;

/// The ecosystem value accepted by `--ecosystem`, with the current error sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EcosystemValue(pub scaffold_core::init::Ecosystem);

impl FromStr for EcosystemValue {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        scaffold_core::init::Ecosystem::parse(value)
            .map(Self)
            .ok_or_else(|| {
                format!("--ecosystem must be rust, typescript, python or go, not {value:?}")
            })
    }
}

/// The package `features` value, with the current error sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FeaturesValue(pub bool);

impl FromStr for FeaturesValue {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "all" => Ok(Self(true)),
            "default" => Ok(Self(false)),
            other => Err(format!(
                "--features must be default or all (the package's features option, not a list of cargo features), not {other:?}"
            )),
        }
    }
}

/// A whole number of at least 1, read the way JavaScript's `Number()` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct WholeNumber(pub u64);

impl FromStr for WholeNumber {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = "needs a whole number of at least 1";
        let n = text.trim().parse::<f64>().map_err(|_| error)?;
        if n.is_finite() && n.fract() == 0.0 && (1.0..9.0e15).contains(&n) {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the value is checked to be a whole number between 1 and 9e15"
            )]
            Ok(Self(n as u64))
        } else {
            Err(error)
        }
    }
}

#[derive(Debug, Default, Args)]
pub(crate) struct SourceArgs {
    /// Package evaluation cache folder
    #[usage(long, value_name = "DIR")]
    pub(crate) cache_dir: Option<PathBuf>,

    /// Let pkl read files under this local package folder
    #[usage(long, value_name = "DIR")]
    pub(crate) allow_local_package: Vec<PathBuf>,

    /// How many times a network fetch is tried
    #[usage(long, default = "3", allow_negative_numbers, value_name = "N")]
    pub(crate) attempts: WholeNumber,
}

#[derive(Debug, Args)]
pub(crate) struct RootedSourceArgs {
    /// Repository root to work in
    #[usage(long, value_name = "DIR")]
    pub(crate) root: Option<PathBuf>,

    #[usage(flatten)]
    pub(crate) source: SourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct InitRequestArgs {
    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,

    /// Project ecosystem
    #[usage(long, value_name = "ECOSYSTEM")]
    pub(crate) ecosystem: Option<EcosystemValue>,

    /// Rust toolchain version
    #[usage(long, value_name = "X.Y.Z")]
    pub(crate) toolchain: Option<String>,

    /// Releases API URL for choosing the package version
    #[usage(long, value_name = "URL")]
    pub(crate) url: Option<String>,

    /// Published package version to amend
    #[usage(long, value_name = "X.Y.Z")]
    pub(crate) package_version: Option<String>,

    /// cargo-dist binary
    #[usage(long)]
    pub(crate) binary: bool,

    /// Binary crate name
    #[usage(long, value_name = "NAME")]
    pub(crate) crate_name: Option<String>,

    /// Ship a skill
    #[usage(long)]
    pub(crate) skills: bool,

    /// Skill name
    #[usage(long, value_name = "NAME")]
    pub(crate) skill_name: Option<String>,

    /// Repository is the skill auditor itself
    #[usage(long)]
    pub(crate) composite_action: bool,

    /// Git dependency Dependabot must leave alone
    #[usage(long, value_name = "NAME")]
    pub(crate) git_dependency_ignore: Vec<String>,

    /// Package features option
    #[usage(long, value_name = "FEATURES")]
    pub(crate) features: Option<FeaturesValue>,

    /// Write the files
    #[usage(long)]
    pub(crate) write: bool,

    /// Report adoption to pantheon-scaffold (see `telemetry`); asked at a terminal when neither flag is given
    #[usage(long)]
    pub(crate) telemetry: bool,

    /// Record that this repository does not report adoption
    #[usage(long)]
    pub(crate) no_telemetry: bool,
}

#[derive(Debug, Args)]
pub(crate) struct InitArgs {
    #[usage(flatten)]
    pub(crate) init: InitRequestArgs,

    /// Keep every drifted file as a Preset (migrate only)
    #[usage(long, hide)]
    pub(crate) as_presets: bool,

    /// Replace every drifted file with the Builtin's (migrate only)
    #[usage(long, hide)]
    pub(crate) accept_builtins: bool,

    /// Keep this drifted file as a Preset (migrate only)
    #[usage(long, hide, value_name = "PATH")]
    pub(crate) keep: Vec<String>,

    /// Replace this drifted file with the Builtin's (migrate only)
    #[usage(long, hide, value_name = "PATH")]
    pub(crate) overwrite: Vec<String>,
}

#[derive(Debug, Args)]
pub(crate) struct MigrateArgs {
    #[usage(flatten)]
    pub(crate) init: InitRequestArgs,

    /// Keep every drifted file as a Preset
    #[usage(long)]
    pub(crate) as_presets: bool,

    /// Replace every drifted file with the Builtin's
    #[usage(long)]
    pub(crate) accept_builtins: bool,

    /// Keep this drifted file as a Preset
    #[usage(long, value_name = "PATH")]
    pub(crate) keep: Vec<String>,

    /// Replace this drifted file with the Builtin's
    #[usage(long, value_name = "PATH")]
    pub(crate) overwrite: Vec<String>,

    /// With --write, delete the files a replaced file named and nothing else does
    #[usage(long)]
    pub(crate) remove_orphans: bool,

    /// Leave this workflow out of the duplicate check, and write it into duplicateIgnore
    #[usage(long, value_name = "PATH")]
    pub(crate) ignore_duplicate: Vec<String>,

    /// Print the dry run as one JSON document instead of text; not with --write
    #[usage(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Args)]
pub(crate) struct ContractArgs {
    /// The scaffold config to evaluate; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    /// Print the contract as JSON
    #[usage(long)]
    pub(crate) json: bool,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct RenderArgs {
    /// The scaffold config to render; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    /// Report what would be written, writing nothing
    #[usage(long)]
    pub(crate) dry_run: bool,

    /// Overwrite drifted files
    #[usage(long)]
    pub(crate) force: bool,

    /// Re-render files left out of the manifest
    #[usage(long)]
    pub(crate) repair: bool,

    /// Refuse a package that fails a gate
    #[usage(long)]
    pub(crate) strict: bool,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct CheckArgs {
    /// The scaffold config to check; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    /// Fail on a warning
    #[usage(long)]
    pub(crate) strict: bool,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct DoctorArgs {
    /// The scaffold config to read; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    /// Print JSON
    #[usage(long)]
    pub(crate) json: bool,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct BuiltinsArgs {
    /// The scaffold config to read; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    /// Print JSON
    #[usage(long)]
    pub(crate) json: bool,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct TelemetryArgs {
    /// The scaffold config to report on; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    /// Print the report as it would be sent, and send nothing
    #[usage(long)]
    pub(crate) print: bool,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct DetachArgs {
    /// Repository root to work in
    #[usage(long, value_name = "DIR")]
    pub(crate) root: Option<PathBuf>,

    /// Report what would be deleted, deleting nothing
    #[usage(long)]
    pub(crate) dry_run: bool,

    /// Delete files that were edited by hand
    #[usage(long)]
    pub(crate) force: bool,
}

#[derive(Debug, Args)]
pub(crate) struct LatestArgs {
    /// Offer pre-releases too
    #[usage(long)]
    pub(crate) include_prereleases: bool,

    /// Releases API URL
    #[usage(long, value_name = "URL")]
    pub(crate) url: Option<String>,

    /// Repository root for the known-bad cache
    #[usage(long, value_name = "DIR")]
    pub(crate) root: Option<PathBuf>,

    /// How many times a network fetch is tried
    #[usage(long, default = "3", allow_negative_numbers, value_name = "N")]
    pub(crate) attempts: WholeNumber,
}

#[derive(Debug, Args)]
pub(crate) struct FreshnessArgs {
    /// Freshness record URL
    #[usage(long, value_name = "URL")]
    pub(crate) url: Option<String>,

    /// Maximum age in days
    #[usage(long, value_name = "N", default = "30", allow_negative_numbers)]
    pub(crate) max_age_days: WholeNumber,

    /// How many times a network fetch is tried
    #[usage(long, default = "3", allow_negative_numbers, value_name = "N")]
    pub(crate) attempts: WholeNumber,
}

#[derive(Debug, Args)]
pub(crate) struct UpgradeArgs {
    /// Release version to upgrade to
    #[usage(value_name = "VERSION")]
    pub(crate) version: String,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,

    /// Config file to edit
    #[usage(long, value_name = "FILE")]
    pub(crate) config: Option<String>,

    /// Report what would change, changing nothing
    #[usage(long)]
    pub(crate) dry_run: bool,

    /// Allow moving to an older version
    #[usage(long)]
    pub(crate) force: bool,

    /// Do not render after upgrading
    #[usage(long)]
    pub(crate) no_render: bool,

    /// Fail on a warning
    #[usage(long)]
    pub(crate) strict: bool,
}

#[derive(Debug, Args)]
pub(crate) struct BacklogRenderArgs {
    /// Saved issues payload
    #[usage(long, value_name = "FILE")]
    pub(crate) issues: Option<String>,

    /// Rank only issues at a planned or started native Status: status
    #[usage(long, value_name = "GATE")]
    pub(crate) gate: Option<GateName>,

    /// Rank only issues whose FIELD reads Ready (deprecated: use --gate status)
    #[usage(long, value_name = "FIELD")]
    pub(crate) readiness: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct BacklogMigrateStatusArgs {
    /// The readiness field whose Ready issues move
    #[usage(long, value_name = "FIELD")]
    pub(crate) from: String,

    /// Move them, rather than list what would move
    #[usage(long)]
    pub(crate) apply: bool,
}

#[derive(Debug, Args)]
pub(crate) struct BacklogPublishArgs {
    /// Saved issues payload
    #[usage(long, value_name = "FILE")]
    pub(crate) issues: Option<String>,

    /// Rank only issues at a planned or started native Status: status
    #[usage(long, value_name = "GATE")]
    pub(crate) gate: Option<GateName>,

    /// Rank only issues whose FIELD reads Ready (deprecated: use --gate status)
    #[usage(long, value_name = "FIELD")]
    pub(crate) readiness: Option<String>,

    /// Print and say what would change, writing nothing
    #[usage(long)]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Subcommands)]
pub(crate) enum BacklogAction {
    /// Print the backlog page
    Render(BacklogRenderArgs),
    /// Publish the backlog page to its issue
    Publish(BacklogPublishArgs),
    /// Move issues whose readiness field reads Ready to the first planned native Status
    MigrateStatus(BacklogMigrateStatusArgs),
}

#[derive(Debug, Args)]
pub(crate) struct BacklogArgs {
    #[usage(subcommand)]
    pub(crate) action: BacklogAction,
}

#[derive(Debug, Args)]
pub(crate) struct SettingsCheckArgs {
    /// The scaffold config to read; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Args)]
pub(crate) struct SettingsApplyArgs {
    /// The scaffold config to read; default the one in --root
    #[usage(value_name = "SCAFFOLD_PKL")]
    pub(crate) scaffold: Option<String>,

    /// Turn the missing settings on, rather than list them
    #[usage(long)]
    pub(crate) write: bool,

    #[usage(flatten)]
    pub(crate) rooted: RootedSourceArgs,
}

#[derive(Debug, Subcommands)]
pub(crate) enum SettingsAction {
    /// Compare the settings with GitHub, changing nothing
    Check(SettingsCheckArgs),
    /// List the missing settings, or turn them on with --write
    Apply(SettingsApplyArgs),
}

#[derive(Debug, Args)]
pub(crate) struct SettingsArgs {
    #[usage(subcommand)]
    pub(crate) action: SettingsAction,
}

#[derive(Debug, Args)]
pub(crate) struct SitePrepareArgs {
    /// Repository root to work in
    #[usage(long, value_name = "DIR")]
    pub(crate) root: Option<PathBuf>,
}

#[derive(Debug, Subcommands)]
pub(crate) enum SiteAction {
    /// Write the pages the site is built from, or list what is wrong with them
    Prepare(SitePrepareArgs),
}

#[derive(Debug, Args)]
pub(crate) struct SiteArgs {
    #[usage(subcommand)]
    pub(crate) action: SiteAction,
}

/// The runner: render and check a repository's scaffold.
#[derive(Debug, Cli)]
#[usage(
    bin = "pantheon-scaffold",
    name = "pantheon-scaffold",
    version = VERSION,
    about = "Render, check and upgrade the GitHub CI/CD of pantheon repositories",
    unknown_flags = "error",
    args_override_self = true
)]
pub(crate) struct RunnerCli {
    #[usage(subcommand)]
    pub(crate) command: RunnerCommand,
}

#[derive(Debug, Subcommands)]
pub(crate) enum RunnerCommand {
    /// Evaluate a config and report what it holds
    Contract(ContractArgs),
    /// Render a repository's files
    Render(RenderArgs),
    /// Check rendered files for drift
    Check(CheckArgs),
    /// Report whether a config is valid and consistent
    Doctor(DoctorArgs),
    /// List what the package offers, what is on and how to switch on the rest
    Builtins(BuiltinsArgs),
    /// Remove the rendered files, keeping them as plain files
    Detach(DetachArgs),
    /// Print the latest qualifying release
    Latest(LatestArgs),
    /// Check how old the freshness record is
    Freshness(FreshnessArgs),
    /// Upgrade a repository to a release
    Upgrade(UpgradeArgs),
    /// Say what adoption reporting sends, or print this repository's report
    Telemetry(TelemetryArgs),
    /// Set up a new project
    Init(InitArgs),
    /// Bring an existing repository under the scaffold
    Migrate(MigrateArgs),
    /// Print, list, write or install the migrate-repository skill
    Skill(SkillArgs),
    /// Print or publish the backlog order
    Backlog(BacklogArgs),
    /// Compare or turn on the GitHub security settings the config asks for
    Settings(SettingsArgs),
    /// Prepare the documentation site from the repository's Markdown
    Site(SiteArgs),
}

/// The parsed runner command, with the `Flags` the existing command implementations read.
#[derive(Debug)]
pub(crate) enum Invocation {
    Contract {
        config: Option<String>,
        flags: Flags,
    },
    Render {
        config: Option<String>,
        flags: Flags,
    },
    Check {
        config: Option<String>,
        flags: Flags,
    },
    Doctor {
        config: Option<String>,
        flags: Flags,
    },
    Builtins {
        config: Option<String>,
        flags: Flags,
    },
    Telemetry {
        config: Option<String>,
        flags: Flags,
    },
    Detach {
        flags: Flags,
    },
    Latest {
        flags: Flags,
    },
    Freshness {
        flags: Flags,
    },
    Upgrade {
        version: String,
        flags: Flags,
    },
    Init {
        flags: Flags,
    },
    Migrate {
        flags: Flags,
    },
    Skill(SkillArgs),
    Backlog {
        action: Action,
        issues: Option<String>,
        dry_run: bool,
        gate: Option<GateName>,
        readiness: Option<String>,
    },
    BacklogMigrateStatus {
        field: String,
        apply: bool,
    },
    Settings {
        action: scaffold_core::settings::Action,
        config: Option<String>,
        flags: Flags,
    },
    SitePrepare {
        root: PathBuf,
    },
}

/// Resolve a path against the working directory, folding `.` and `..`, as the old parser did.
fn resolve_path(cwd: &Path, value: &Path) -> PathBuf {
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

fn base_flags(cwd: &Path) -> Flags {
    Flags {
        root: cwd.to_owned(),
        ..Flags::default()
    }
}

fn with_source(mut flags: Flags, cwd: &Path, rooted: RootedSourceArgs) -> Flags {
    if let Some(root) = rooted.root {
        flags.root = resolve_path(cwd, &root);
    }
    flags.cache_dir = rooted.source.cache_dir.map(|p| resolve_path(cwd, &p));
    flags.local = rooted
        .source
        .allow_local_package
        .into_iter()
        .map(|p| resolve_path(cwd, &p))
        .collect();
    flags.attempts =
        u32::try_from(rooted.source.attempts.0.min(u64::from(u32::MAX))).unwrap_or(u32::MAX);
    flags
}

fn with_init(mut flags: Flags, cwd: &Path, init: InitRequestArgs) -> Flags {
    flags = with_source(flags, cwd, init.rooted);
    flags.ecosystem = init.ecosystem.map(|value| value.0);
    flags.toolchain = init.toolchain;
    flags.package_version = init.package_version;
    flags.url = init.url;
    flags.binary = init.binary;
    flags.crate_name = init.crate_name;
    flags.skills = init.skills;
    flags.skill_name = init.skill_name;
    flags.composite_action = init.composite_action;
    flags.git_dependency_ignore = init.git_dependency_ignore;
    flags.features_all = init.features.is_some_and(|value| value.0);
    flags.write = init.write;
    flags.telemetry = init.telemetry;
    flags.no_telemetry = init.no_telemetry;
    flags
}

fn rooted_flags(cwd: &Path, rooted: RootedSourceArgs) -> Flags {
    with_source(base_flags(cwd), cwd, rooted)
}

fn root_flags(cwd: &Path, root: Option<PathBuf>) -> Flags {
    let mut flags = base_flags(cwd);
    if let Some(root) = root {
        flags.root = resolve_path(cwd, &root);
    }
    flags
}

fn attempts(attempts: WholeNumber) -> u32 {
    u32::try_from(attempts.0.min(u64::from(u32::MAX))).unwrap_or(u32::MAX)
}

/// Convert a parsed command into the internal invocation form.
pub(crate) fn invoke(cli: RunnerCli, cwd: &Path) -> Invocation {
    match cli.command {
        RunnerCommand::Contract(c) => Invocation::Contract {
            config: c.scaffold,
            flags: json_flags(cwd, c.json, c.rooted),
        },
        RunnerCommand::Render(c) => Invocation::Render {
            config: c.scaffold,
            flags: Flags {
                dry_run: c.dry_run,
                force: c.force,
                repair: c.repair,
                strict: c.strict,
                ..rooted_flags(cwd, c.rooted)
            },
        },
        RunnerCommand::Check(c) => Invocation::Check {
            config: c.scaffold,
            flags: Flags {
                strict: c.strict,
                ..rooted_flags(cwd, c.rooted)
            },
        },
        RunnerCommand::Telemetry(c) => Invocation::Telemetry {
            config: c.scaffold,
            flags: Flags {
                print: c.print,
                ..rooted_flags(cwd, c.rooted)
            },
        },
        RunnerCommand::Builtins(c) => Invocation::Builtins {
            config: c.scaffold,
            flags: json_flags(cwd, c.json, c.rooted),
        },
        RunnerCommand::Doctor(c) => Invocation::Doctor {
            config: c.scaffold,
            flags: json_flags(cwd, c.json, c.rooted),
        },
        RunnerCommand::Detach(c) => Invocation::Detach {
            flags: Flags {
                dry_run: c.dry_run,
                force: c.force,
                ..root_flags(cwd, c.root)
            },
        },
        RunnerCommand::Latest(c) => Invocation::Latest {
            flags: Flags {
                include_prereleases: c.include_prereleases,
                url: c.url,
                attempts: attempts(c.attempts),
                ..root_flags(cwd, c.root)
            },
        },
        RunnerCommand::Freshness(c) => Invocation::Freshness {
            flags: Flags {
                url: c.url,
                max_age_days: c.max_age_days.0,
                attempts: attempts(c.attempts),
                ..base_flags(cwd)
            },
        },
        RunnerCommand::Upgrade(c) => Invocation::Upgrade {
            version: c.version,
            flags: Flags {
                config: c.config,
                dry_run: c.dry_run,
                force: c.force,
                no_render: c.no_render,
                strict: c.strict,
                ..rooted_flags(cwd, c.rooted)
            },
        },
        RunnerCommand::Init(c) => Invocation::Init {
            flags: Flags {
                as_presets: c.as_presets,
                accept_builtins: c.accept_builtins,
                keep: c.keep,
                overwrite: c.overwrite,
                ..with_init(base_flags(cwd), cwd, c.init)
            },
        },
        RunnerCommand::Migrate(c) => Invocation::Migrate {
            flags: Flags {
                as_presets: c.as_presets,
                accept_builtins: c.accept_builtins,
                keep: c.keep,
                overwrite: c.overwrite,
                remove_orphans: c.remove_orphans,
                ignore_duplicate: c.ignore_duplicate,
                json: c.json,
                ..with_init(base_flags(cwd), cwd, c.init)
            },
        },
        RunnerCommand::Skill(c) => Invocation::Skill(c),
        RunnerCommand::Backlog(c) => backlog_invocation(c),
        RunnerCommand::Settings(c) => settings_invocation(c, cwd),
        RunnerCommand::Site(c) => site_invocation(c, cwd),
    }
}

/// The flags of a command that reads a config and can print JSON.
fn json_flags(cwd: &Path, json: bool, rooted: RootedSourceArgs) -> Flags {
    Flags {
        json,
        ..rooted_flags(cwd, rooted)
    }
}

/// The `settings` subcommand as an invocation.
fn settings_invocation(c: SettingsArgs, cwd: &Path) -> Invocation {
    use scaffold_core::settings::Action as Settings;
    let (action, config, rooted) = match c.action {
        SettingsAction::Check(c) => (Settings::Check, c.scaffold, c.rooted),
        SettingsAction::Apply(a) => (Settings::Apply { write: a.write }, a.scaffold, a.rooted),
    };
    Invocation::Settings {
        action,
        config,
        flags: rooted_flags(cwd, rooted),
    }
}

/// The `site` subcommand as an invocation.
fn site_invocation(c: SiteArgs, cwd: &Path) -> Invocation {
    match c.action {
        SiteAction::Prepare(p) => Invocation::SitePrepare {
            root: resolve_path(cwd, &p.root.unwrap_or_default()),
        },
    }
}

/// The `backlog` subcommand as an invocation.
fn backlog_invocation(c: BacklogArgs) -> Invocation {
    match c.action {
        BacklogAction::Render(r) => Invocation::Backlog {
            action: Action::Render,
            issues: r.issues,
            dry_run: false,
            gate: r.gate,
            readiness: r.readiness,
        },
        BacklogAction::Publish(p) => Invocation::Backlog {
            action: Action::Publish,
            issues: p.issues,
            dry_run: p.dry_run,
            gate: p.gate,
            readiness: p.readiness,
        },
        BacklogAction::MigrateStatus(m) => Invocation::BacklogMigrateStatus {
            field: m.from,
            apply: m.apply,
        },
    }
}

/// Parse a command line for tests, rendering any usage error as the process would.
#[cfg(test)]
pub(crate) fn parse_for_test(args: &[&str], cwd: &Path) -> Result<Invocation, String> {
    let refs: Vec<&std::ffi::OsStr> = args.iter().map(|a| std::ffi::OsStr::new(*a)).collect();
    RunnerCli::parse_from(&refs)
        .map(|cli| invoke(cli, cwd))
        .map_err(|error| usage_rs::render_failure_plain(RunnerCli::spec(), &refs, &error))
}
