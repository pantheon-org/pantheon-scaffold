//! The release tool's CLI definition in `usage-rs`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use usage_rs::{Args, Cli, Subcommands};

use crate::adoption::{IsoDate, Weeks};
use crate::baseline;
use crate::json::resolve;

/// A positive number of hours for `notify --since`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hours(pub u64);

impl FromStr for Hours {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.parse::<u64>() {
            Ok(n) if n > 0 => Ok(Self(n)),
            _ => Err(format!(
                "--since needs a positive number of hours, not {text:?}"
            )),
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct TagArgs {
    /// Release tag
    #[usage(value_name = "TAG")]
    pub(crate) tag: String,
}

#[derive(Debug, Args)]
pub(crate) struct CheckTagArgs {
    /// Tag to check
    #[usage(value_name = "TAG")]
    pub(crate) tag: String,

    /// Also require the checked-out commit to be on origin/main (a tag push; a dry run on a branch leaves it out)
    #[usage(long)]
    pub(crate) require_main: bool,
}

#[derive(Debug, Args)]
pub(crate) struct ChecksumsArgs {
    /// Directory holding the release assets
    #[usage(value_name = "DIR")]
    pub(crate) dir: String,

    /// Version the assets were built from
    #[usage(value_name = "VERSION")]
    pub(crate) version: String,
}

#[derive(Debug, Subcommands)]
pub(crate) enum ReleaseAssetsAction {
    /// Check that a tag agrees with pkl/PklProject
    CheckTag(CheckTagArgs),
    /// Print the version from pkl/PklProject
    Version,
    /// Write checksums.txt for the assets in a directory
    Checksums(ChecksumsArgs),
}

#[derive(Debug, Args)]
pub(crate) struct ReleaseAssetsArgs {
    #[usage(subcommand)]
    pub(crate) action: ReleaseAssetsAction,
}

#[derive(Debug, Subcommands)]
pub(crate) enum PromoteAction {
    /// Check whether a pre-release can be promoted
    Check(TagArgs),
    /// Promote a pre-release to stable
    Promote(TagArgs),
}

#[derive(Debug, Args)]
pub(crate) struct PromoteArgs {
    #[usage(subcommand)]
    pub(crate) action: PromoteAction,
}

#[derive(Debug, Args)]
pub(crate) struct UpdatePinsArgs {
    /// Pins file to read
    #[usage(long, value_name = "FILE")]
    pub(crate) pins: Option<PathBuf>,

    /// Do not write changes
    #[usage(long)]
    pub(crate) no_write: bool,

    /// Write the freshness record here
    #[usage(long, value_name = "FILE")]
    pub(crate) freshness_out: Option<PathBuf>,

    /// Write the change summary here
    #[usage(long, value_name = "FILE")]
    pub(crate) summary: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct SmokeArgs {
    /// Runner binary to test
    #[usage(value_name = "BINARY")]
    pub(crate) binary: PathBuf,

    /// Version the binary should report
    #[usage(long, value_name = "X.Y.Z")]
    pub(crate) version: Option<String>,

    /// Checkout to read the fixtures from
    #[usage(long, value_name = "CHECKOUT")]
    pub(crate) repo: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct SnapshotArgs {
    /// Tree to render
    #[usage(value_name = "TREE_ROOT")]
    pub(crate) tree: String,

    /// Runner binary to test
    #[usage(value_name = "BINARY")]
    pub(crate) binary: String,

    /// Output snapshot folder
    #[usage(value_name = "OUT_DIR")]
    pub(crate) out: String,

    /// Presence API spelling
    #[usage(long, value_name = "OLD|NEW", choices("old", "new"), default = "new")]
    pub(crate) api: String,
}

#[derive(Debug, Args)]
pub(crate) struct CompareArgs {
    /// Baseline folder or frozen baseline.json
    #[usage(value_name = "BASELINE")]
    pub(crate) baseline: String,

    /// Candidate snapshot folder
    #[usage(value_name = "CANDIDATE")]
    pub(crate) candidate: String,
}

#[derive(Debug, Args)]
pub(crate) struct FreezeArgs {
    /// Snapshot folder
    #[usage(value_name = "SNAPSHOT_DIR")]
    pub(crate) snapshot: String,
}

#[derive(Debug, Args)]
pub(crate) struct PackagedArgs {
    /// Tree to package
    #[usage(value_name = "TREE_ROOT")]
    pub(crate) tree: String,

    /// Runner binary to test
    #[usage(value_name = "BINARY")]
    pub(crate) binary: String,

    /// Working folder
    #[usage(value_name = "WORK_DIR")]
    pub(crate) work: String,
}

#[derive(Debug, Args)]
pub(crate) struct BaselineCheckArgs {
    /// Baseline snapshot folder
    #[usage(value_name = "BASELINE")]
    pub(crate) baseline: String,

    /// Runner binary to test
    #[usage(value_name = "BINARY")]
    pub(crate) binary: String,

    /// Optional working folder
    #[usage(value_name = "WORK_DIR")]
    pub(crate) work: Option<String>,

    /// Presence API spelling
    #[usage(long, value_name = "OLD|NEW", choices("old", "new"), default = "new")]
    pub(crate) api: String,
}

#[derive(Debug, Subcommands)]
pub(crate) enum BaselineAction {
    /// Render a tree and write its snapshot
    Snapshot(SnapshotArgs),
    /// Compare two snapshots
    Compare(CompareArgs),
    /// Freeze a snapshot folder to JSON
    Freeze(FreezeArgs),
    /// Render the packaged tree and compare
    Packaged(PackagedArgs),
    /// Snapshot the current directory and compare with a baseline
    Check(BaselineCheckArgs),
}

#[derive(Debug, Args)]
pub(crate) struct BaselineArgs {
    #[usage(subcommand)]
    pub(crate) action: BaselineAction,
}

#[derive(Debug, Args)]
pub(crate) struct BuildRustArgs {
    /// Release target
    #[usage(long, value_name = "TARGET")]
    pub(crate) target: String,

    /// Version to embed
    #[usage(long, value_name = "X.Y.Z")]
    pub(crate) version: Option<String>,

    /// Output folder
    #[usage(long, value_name = "DIR")]
    pub(crate) out: Option<PathBuf>,

    /// Print the plan and exit
    #[usage(long)]
    pub(crate) print_plan: bool,
}

#[derive(Debug, Subcommands)]
pub(crate) enum NotDoingAction {
    /// Render the page
    Render,
    /// Check the page for drift
    Check,
    /// List entries past review
    Due,
}

#[derive(Debug, Args)]
pub(crate) struct NotDoingArgs {
    #[usage(subcommand)]
    pub(crate) action: NotDoingAction,
}

#[derive(Debug, Args)]
pub(crate) struct AdoptionReceiveArgs {
    /// File holding the comment body to receive
    #[usage(long, value_name = "FILE")]
    pub(crate) body: PathBuf,

    /// Mark the record verified: the comment came from the verifier, which proved the repository with an OIDC token
    #[usage(long)]
    pub(crate) verified: bool,
}

#[derive(Debug, Args)]
pub(crate) struct AdoptionRenderArgs {
    /// Newest release, to count the consumers behind it
    #[usage(long, value_name = "X.Y.Z")]
    pub(crate) latest: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct AdoptionStaleArgs {
    /// Weeks of silence after which a consumer is named
    #[usage(long, value_name = "WEEKS", default = "6")]
    pub(crate) weeks: Weeks,
}

#[derive(Debug, Subcommands)]
pub(crate) enum AdoptionAction {
    /// Validate a pushed report and keep it as a dated file
    Receive(AdoptionReceiveArgs),
    /// Print the adoption page built from the kept reports
    Render(AdoptionRenderArgs),
    /// Name the consumers that reported and then went silent
    Stale(AdoptionStaleArgs),
}

#[derive(Debug, Args)]
pub(crate) struct AdoptionArgs {
    /// Folder holding the kept reports, one folder per consumer
    #[usage(long, value_name = "DIR")]
    pub(crate) data: PathBuf,

    /// The day to use, written YYYY-MM-DD
    #[usage(long, value_name = "DATE")]
    pub(crate) today: IsoDate,

    #[usage(subcommand)]
    pub(crate) action: AdoptionAction,
}

#[derive(Debug, Subcommands)]
pub(crate) enum ToolsAction {
    /// Check the verified dates of the pinned values
    Check,
}

#[derive(Debug, Args)]
pub(crate) struct ToolsArgs {
    #[usage(subcommand)]
    pub(crate) action: ToolsAction,
}

#[derive(Debug, Subcommands)]
pub(crate) enum DenyAction {
    /// List the advisory ignores due for review
    Due,
}

#[derive(Debug, Args)]
pub(crate) struct DenyArgs {
    #[usage(subcommand)]
    pub(crate) action: DenyAction,
}

#[derive(Debug, Args)]
pub(crate) struct IssuesArgs {
    /// Saved issues payload
    #[usage(long, value_name = "FILE")]
    pub(crate) issues: Option<String>,

    /// Rank only issues at a planned or started native Status: status
    #[usage(long, value_name = "GATE")]
    pub(crate) gate: Option<scaffold_core::backlog::GateName>,

    /// Rank only issues whose FIELD reads Ready (deprecated: use --gate status)
    #[usage(long, value_name = "FIELD")]
    pub(crate) readiness: Option<String>,
}

#[derive(Debug, Subcommands)]
pub(crate) enum ReleaseBacklogAction {
    /// Print the order
    Render(IssuesArgs),
    /// Check every open issue is rated
    Check(IssuesArgs),
}

#[derive(Debug, Args)]
pub(crate) struct ReleaseBacklogArgs {
    #[usage(subcommand)]
    pub(crate) action: ReleaseBacklogAction,
}

#[derive(Debug, Args)]
pub(crate) struct NotifyArgs {
    /// Body of the notice; read from the root unless absolute
    #[usage(long, value_name = "FILE")]
    pub(crate) message_file: String,

    /// Active window in hours
    #[usage(long, value_name = "HOURS", default = "24")]
    pub(crate) since: Hours,

    /// Print the targets and text, sending nothing
    #[usage(long)]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct WorktreesListArgs {
    /// Branch that work must be on to count as merged
    #[usage(long, value_name = "REF", default = "origin/main")]
    pub(crate) base: String,
}

#[derive(Debug, Args)]
pub(crate) struct WorktreesPruneArgs {
    /// Branch that work must be on to count as merged
    #[usage(long, value_name = "REF", default = "origin/main")]
    pub(crate) base: String,

    /// Remove the worktrees, instead of printing what would be removed
    #[usage(long)]
    pub(crate) apply: bool,

    /// Also remove worktrees with uncommitted files or work that has not landed
    #[usage(long)]
    pub(crate) force: bool,

    /// Also delete build output that no worktree claims
    #[usage(long)]
    pub(crate) sweep_targets: bool,
}

#[derive(Debug, Subcommands)]
pub(crate) enum WorktreesAction {
    /// List the linked worktrees, where their work stands and how much build output they hold
    List(WorktreesListArgs),
    /// Remove the worktrees whose work has landed
    Prune(WorktreesPruneArgs),
}

#[derive(Debug, Args)]
pub(crate) struct WorktreesArgs {
    #[usage(subcommand)]
    pub(crate) action: WorktreesAction,
}

/// The release tool: maintenance commands for this repository.
#[derive(Debug, Cli)]
#[usage(
    bin = "scaffold-release",
    name = "scaffold-release",
    about = "Maintenance tools for pantheon-scaffold releases and backlog",
    unknown_flags = "error",
    args_override_self = true
)]
pub(crate) struct ReleaseCli {
    #[usage(subcommand)]
    pub(crate) command: ReleaseCommand,
}

#[derive(Debug, Subcommands)]
pub(crate) enum ReleaseCommand {
    /// Package version and release asset helpers
    ReleaseAssets(ReleaseAssetsArgs),
    /// Check or promote a pre-release
    Promote(PromoteArgs),
    /// Check and update pinned tools
    UpdatePins(UpdatePinsArgs),
    /// Smoke test a built runner binary
    Smoke(SmokeArgs),
    /// Render and compare baseline snapshots
    Baseline(BaselineArgs),
    /// Build the runner for a release target
    BuildRust(BuildRustArgs),
    /// Render, check and list the not-doing record
    NotDoing(NotDoingArgs),
    /// Check the freshness of the hand-pinned tools
    Tools(ToolsArgs),
    /// Check the review dates of the deny.toml advisory ignores
    Deny(DenyArgs),
    /// Render or check the backlog order
    Backlog(ReleaseBacklogArgs),
    /// Send a session notice
    Notify(NotifyArgs),
    /// Inventory and prune the linked worktrees
    Worktrees(WorktreesArgs),
    /// Keep, render and check the consumer adoption history
    Adoption(AdoptionArgs),
}

fn api(value: &str) -> baseline::snapshot::Api {
    if value == "old" {
        baseline::snapshot::Api::Old
    } else {
        baseline::snapshot::Api::New
    }
}

fn resolve_path(root: &Path, path: &Path) -> PathBuf {
    resolve(&path.to_string_lossy(), root)
}

fn baseline_command(a: BaselineArgs, root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match a.action {
        BaselineAction::Snapshot(a) => {
            let args = baseline::snapshot::Args {
                tree: resolve(&a.tree, root),
                binary: resolve(&a.binary, root),
                out: resolve(&a.out, root),
                api: api(&a.api),
            };
            baseline::snapshot::snapshot(&args, out, err)
        }
        BaselineAction::Compare(a) => baseline::compare::compare(
            &resolve(&a.baseline, root),
            &resolve(&a.candidate, root),
            out,
            err,
        ),
        BaselineAction::Freeze(a) => {
            baseline::freeze::freeze(&resolve(&a.snapshot, root), out, err)
        }
        BaselineAction::Packaged(a) => baseline::packaged::packaged(
            &resolve(&a.tree, root),
            &resolve(&a.binary, root),
            &resolve(&a.work, root),
            out,
            err,
        ),
        BaselineAction::Check(a) => baseline_check(a, root, out, err),
    }
}

fn adoption_command(a: AdoptionArgs, root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let action = match a.action {
        AdoptionAction::Receive(r) => crate::adoption::Action::Receive {
            body: resolve_path(root, &r.body),
            verified: r.verified,
        },
        AdoptionAction::Render(r) => crate::adoption::Action::Render { latest: r.latest },
        AdoptionAction::Stale(s) => crate::adoption::Action::Stale { weeks: s.weeks.0 },
    };
    crate::adoption::command(action, &resolve_path(root, &a.data), a.today.0, out, err)
}

fn worktrees_command(
    a: WorktreesArgs,
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match a.action {
        WorktreesAction::List(l) => crate::worktrees::Options {
            base: l.base,
            mode: crate::worktrees::Mode::List,
        },
        WorktreesAction::Prune(p) => crate::worktrees::Options {
            base: p.base,
            mode: crate::worktrees::Mode::Prune(crate::worktrees::PruneOptions {
                apply: p.apply,
                force: p.force,
                sweep_targets: p.sweep_targets,
            }),
        },
    };
    crate::worktrees::command(&options, root, out, err)
}

/// Runs a parsed command line. Exit 0 on success, 1 for a refusal or failure.
pub(crate) fn dispatch(
    cli: ReleaseCli,
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match cli.command {
        ReleaseCommand::ReleaseAssets(a) => run_release_assets(a, root, out, err),
        ReleaseCommand::Promote(a) => match a.action {
            PromoteAction::Check(t) => crate::promote::command(&t.tag, true, root, out, err),
            PromoteAction::Promote(t) => crate::promote::command(&t.tag, false, root, out, err),
        },
        ReleaseCommand::UpdatePins(a) => {
            let options = crate::update_pins::Options {
                pins: a.pins.unwrap_or_else(|| root.join("pkl/Pins.pkl")),
                no_write: a.no_write,
                freshness_out: a.freshness_out,
                summary: a.summary,
            };
            crate::update_pins::command(options, out, err)
        }
        ReleaseCommand::Smoke(a) => {
            let args = crate::smoke::Args {
                binary: resolve_path(root, &a.binary),
                version: a.version.unwrap_or_else(|| "0.0.0".to_owned()),
                repo: a
                    .repo
                    .map(|p| resolve_path(root, &p))
                    .unwrap_or_else(|| resolve(".", root)),
            };
            crate::smoke::command(&args, out, err)
        }
        ReleaseCommand::Baseline(a) => baseline_command(a, root, out, err),
        ReleaseCommand::BuildRust(a) => {
            let args = crate::build_rust::Args {
                target: a.target,
                version: a.version.unwrap_or_else(|| "0.0.0".to_owned()),
                out: a
                    .out
                    .map(|p| resolve_path(root, &p))
                    .unwrap_or_else(|| resolve("dist", root)),
                print_plan: a.print_plan,
            };
            crate::build_rust::command(args, root, out, err)
        }
        ReleaseCommand::NotDoing(a) => {
            let action = match a.action {
                NotDoingAction::Render => crate::not_doing::Action::Render,
                NotDoingAction::Check => crate::not_doing::Action::Check,
                NotDoingAction::Due => crate::not_doing::Action::Due,
            };
            crate::not_doing::command(action, root, out, err)
        }
        ReleaseCommand::Tools(a) => match a.action {
            ToolsAction::Check => crate::tools::command(root, out, err),
        },
        ReleaseCommand::Deny(a) => match a.action {
            DenyAction::Due => crate::deny::command(root, out, err),
        },
        ReleaseCommand::Backlog(a) => {
            let (action, i) = match a.action {
                ReleaseBacklogAction::Render(i) => (crate::backlog::Action::Render, i),
                ReleaseBacklogAction::Check(i) => (crate::backlog::Action::Check, i),
            };
            match scaffold_core::backlog::Gate::choose(i.gate, i.readiness) {
                Ok(gate) => {
                    crate::backlog::command(action, i.issues.as_deref(), &gate, root, out, err)
                }
                Err(problem) => {
                    let _ = writeln!(err, "{problem}");
                    2
                }
            }
        }
        ReleaseCommand::Adoption(a) => adoption_command(a, root, out, err),
        ReleaseCommand::Notify(a) => {
            let options = crate::notify::Options {
                message: a.message_file,
                hours: a.since.0,
                dry_run: a.dry_run,
            };
            crate::notify::command(options, root, out, err)
        }
        ReleaseCommand::Worktrees(a) => worktrees_command(a, root, out, err),
    }
}

fn run_release_assets(
    args: ReleaseAssetsArgs,
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let result = match args.action {
        ReleaseAssetsAction::CheckTag(a) => crate::project_text(root)
            .and_then(|text| crate::check_tag(&a.tag, &text))
            .and_then(|line| {
                if a.require_main {
                    crate::require_on_main(root)?;
                }
                Ok(line)
            })
            .map(|line| {
                let _ = writeln!(out, "{line}");
            }),
        ReleaseAssetsAction::Version => crate::project_text(root)
            .and_then(|text| crate::pkl_project_version(&text))
            .map(|line| {
                let _ = writeln!(out, "{line}");
            }),
        ReleaseAssetsAction::Checksums(a) => {
            crate::assemble_checksums(Path::new(&a.dir), &a.version).and_then(|text| {
                let file = Path::new(&a.dir).join("checksums.txt");
                std::fs::write(&file, &text).map_err(|e| format!("{}: {e}", file.display()))?;
                let _ = writeln!(out, "{}", text.trim_end());
                Ok(())
            })
        }
    };
    match result {
        Ok(()) => 0,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            1
        }
    }
}

fn baseline_check(
    args: BaselineCheckArgs,
    cwd: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let tmp = match args.work.as_deref().filter(|w| !w.is_empty()) {
        Some(dir) => resolve(dir, cwd),
        None => match tempfile::Builder::new().tempdir() {
            Ok(dir) => dir.keep(),
            Err(e) => {
                let _ = writeln!(err, "{e}");
                return 1;
            }
        },
    };
    let candidate = tmp.join("candidate");
    let _ = std::fs::remove_dir_all(&candidate);
    let parsed = baseline::snapshot::Args {
        tree: resolve(".", cwd),
        binary: resolve(&args.binary, cwd),
        out: candidate.clone(),
        api: api(&args.api),
    };
    let (mut log_out, mut log_err) = (Vec::new(), Vec::new());
    let code = baseline::snapshot::snapshot(&parsed, &mut log_out, &mut log_err);
    let mut log = log_out;
    log.extend(log_err);
    let _ = std::fs::create_dir_all(&tmp);
    let _ = std::fs::write(tmp.join("candidate.log"), &log);
    if code != 0 {
        let text = String::from_utf8_lossy(&log);
        let lines: Vec<&str> = text.lines().collect();
        let _ = writeln!(
            out,
            "{}",
            lines[lines.len().saturating_sub(20)..].join("\n")
        );
        return 1;
    }
    baseline::compare::compare(&resolve(&args.baseline, cwd), &candidate, out, err)
}

/// Parse a command line for tests, rendering any usage error as the process would.
#[cfg(test)]
pub(crate) fn parse_for_test(args: &[&str]) -> Result<ReleaseCli, String> {
    let refs: Vec<&std::ffi::OsStr> = args.iter().map(|a| std::ffi::OsStr::new(*a)).collect();
    ReleaseCli::parse_from(&refs)
        .map_err(|error| usage_rs::render_failure_plain(ReleaseCli::spec(), &refs, &error))
}

#[cfg(test)]
mod tests {
    use super::{Hours, dispatch, parse_for_test};
    use std::path::Path;
    use std::str::FromStr;

    fn run(args: &[&str], root: &Path) -> (i32, String, String) {
        let cli = parse_for_test(args).expect("the command line parses");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = dispatch(cli, root, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn hours_must_be_a_positive_whole_number() {
        assert_eq!(Hours::from_str("24").unwrap().0, 24);
        for bad in ["0", "-1", "1.5", "many", ""] {
            let error = Hours::from_str(bad).unwrap_err();
            assert_eq!(
                error,
                format!("--since needs a positive number of hours, not {bad:?}")
            );
        }
    }

    #[test]
    fn dispatch_returns_the_deny_due_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let (code, _, err) = run(&["deny", "due"], dir.path());
        assert_eq!(code, 2, "a missing deny.toml: {err}");
        std::fs::write(
            dir.path().join("deny.toml"),
            "[advisories]\nignore = [{ id = \"RUSTSEC-0000-0001\", reason = \"Review by 01-01-2000\" }]\n",
        )
        .unwrap();
        let (code, out, _) = run(&["deny", "due"], dir.path());
        assert_eq!(code, 1);
        assert!(out.starts_with("RUSTSEC-0000-0001\t"), "{out}");
    }

    #[test]
    fn dispatch_returns_the_adoption_commands_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let data_arg = data.to_string_lossy().into_owned();
        let (code, out, _) = run(
            &[
                "adoption",
                "--data",
                &data_arg,
                "--today",
                "2026-12-18",
                "render",
            ],
            dir.path(),
        );
        assert_eq!(code, 0);
        assert!(out.contains("No consumer has reported yet."), "{out}");
        let missing = dir.path().join("missing");
        let missing_arg = missing.to_string_lossy().into_owned();
        let (code, _, err) = run(
            &[
                "adoption",
                "--data",
                &data_arg,
                "--today",
                "2026-12-18",
                "receive",
                "--body",
                &missing_arg,
            ],
            dir.path(),
        );
        assert_eq!(code, 1);
        assert!(err.contains("missing"), "{err}");
    }
}
