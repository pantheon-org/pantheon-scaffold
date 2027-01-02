//! Evaluates the consumer's `scaffold.pkl` through the pinned `pkl` binary, ported from `runner/src/pkl.ts`.

use crate::action_updates::workflow_files;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::contract::ContractError;

/// Why pkl gave no document.
#[derive(Debug)]
#[non_exhaustive]
pub enum PklError {
    /// The folder pkl would run in is not a directory.
    NotADirectory { cwd: std::path::PathBuf },
    /// There is no pkl to run.
    NotFound { binary: String },
    /// pkl is there and could not be started.
    Start {
        binary: String,
        source: std::io::Error,
    },
    /// The run took too long.
    Timeout { after: Duration },
    /// The run could not be waited for.
    Wait {
        binary: String,
        source: std::io::Error,
    },
    /// pkl succeeded and did not print JSON.
    NotJson(serde_json::Error),
    /// pkl failed.
    Eval {
        /// What to say first where the package needs a newer runner.
        upgrade: Option<String>,
        code: i32,
        attempts: u32,
        /// Whether the failure was one of fetching the package.
        fetch: bool,
        stderr: String,
    },
}

impl std::fmt::Display for PklError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotADirectory { cwd } => write!(
                f,
                "{}: not a directory, so pkl cannot run there",
                cwd.display()
            ),
            Self::NotFound { binary } => write!(
                f,
                "{binary} was not found: install the pinned pkl with mise"
            ),
            Self::Start { binary, source } => write!(f, "could not start {binary}: {source}"),
            Self::Timeout { after } => write!(
                f,
                "pkl eval timed out after {} seconds",
                after.as_secs_f64()
            ),
            Self::Wait { binary, source } => write!(f, "could not wait for {binary}: {source}"),
            Self::NotJson(_) => f.write_str("pkl eval did not print JSON"),
            Self::Eval {
                upgrade,
                code,
                attempts,
                fetch,
                stderr,
            } => {
                if let Some(upgrade) = upgrade {
                    writeln!(f, "{upgrade}")?;
                }
                write!(f, "pkl eval failed (exit {code})")?;
                if *attempts > 1 {
                    write!(f, " after {attempts} attempts")?;
                }
                let closed = if *fetch { ", failing closed" } else { "" };
                write!(f, "{closed}:\n{stderr}")
            }
        }
    }
}

impl std::error::Error for PklError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start { source, .. } | Self::Wait { source, .. } => Some(source),
            Self::NotJson(cause) => Some(cause),
            Self::NotADirectory { .. }
            | Self::NotFound { .. }
            | Self::Timeout { .. }
            | Self::Eval { .. } => None,
        }
    }
}

impl From<PklError> for ContractError {
    fn from(e: PklError) -> Self {
        Self::Pkl(e)
    }
}

/// Flags that restrict what the consumer's scaffold.pkl may load or read.
pub const ALLOWED_MODULES: &str = "pkl:,file:,package:,projectpackage:";
// package: lets a package module read its own assets, https: lets pkl download the package.
// There is no file: here, so a scaffold.pkl cannot read arbitrary files. The one `prop:` pattern lets it read the properties the runner passes
// (`scaffold.*`, see `once`) and the `pkl.*` ones pkl reads itself, and nothing else.
pub const ALLOWED_RESOURCES: &str = r"package:,projectpackage:,https:,^prop:(scaffold|pkl)\.";

#[derive(Debug)]
pub struct EvalOptions {
    /// Absolute folders whose files a local (file:) package may read, for working on a checkout of the package.
    pub allow_files_under: Vec<PathBuf>,
    /// Attempts for a failure that looks like a network or download problem. Other failures are not retried.
    pub attempts: u32,
    /// Time to wait between attempts.
    pub delay: Duration,
    /// Where pkl keeps downloaded packages. A warm cache lets an offline run render.
    pub cache_dir: Option<PathBuf>,
    /// Extra environment for the pkl process, for tests.
    pub env: Vec<(String, String)>,
    /// How long one pkl run may take before it is stopped. The TypeScript runner has no limit.
    pub timeout: Duration,
    /// The binary to run. `pkl` unless a test points elsewhere.
    pub binary: OsString,
    /// Whether the repository has a `.coderabbit.yaml`, which the `auto` value of `reviewBot` reads. `None` looks for the file in the working
    /// folder; a test sets it so the answer does not depend on the checkout it runs in.
    pub coderabbit_yaml: Option<bool>,
    /// The Renovate configuration file the repository has, relative to the working folder, which the `auto` value of `updater` reads.
    /// `None` looks for the files Renovate reads (`RENOVATE_CONFIG_FILES`), in Renovate's order; `Some("")` says there is none.
    pub renovate_config: Option<String>,
    /// The repository's own workflow files, which the `auto` value of `dependabotGithubActions` reads. `None` lists them in the
    /// working folder (`action_updates::workflow_files`); a test sets it so the answer does not depend on the checkout it runs in.
    pub workflow_files: Option<Vec<String>>,
    /// This runner's version. When an evaluation fails, the package's `requires.runner` is read on its own and a runner older
    /// than it is told to upgrade first, since pkl stops before the contract can be checked. `None` skips that read.
    pub runner_version: Option<String>,
}

impl Default for EvalOptions {
    fn default() -> Self {
        Self {
            allow_files_under: Vec::new(),
            attempts: 3,
            delay: Duration::from_secs(2),
            cache_dir: None,
            env: Vec::new(),
            timeout: Duration::from_secs(120),
            binary: OsString::from("pkl"),
            coderabbit_yaml: None,
            renovate_config: None,
            workflow_files: None,
            runner_version: None,
        }
    }
}

/// The repository configuration files Renovate reads, in the order it looks for them (docs.renovatebot.com, "Configuration options").
/// The first that exists is the one Renovate uses.
pub const RENOVATE_CONFIG_FILES: [&str; 9] = [
    "renovate.json",
    "renovate.json5",
    ".github/renovate.json",
    ".github/renovate.json5",
    ".gitlab/renovate.json",
    ".gitlab/renovate.json5",
    ".renovaterc",
    ".renovaterc.json",
    ".renovaterc.json5",
];

/// The first Renovate configuration file under `dir`, relative to it, or an empty string when there is none.
pub fn renovate_config_in(dir: &Path) -> String {
    RENOVATE_CONFIG_FILES
        .iter()
        .find(|name| dir.join(name).is_file())
        .map(|name| (*name).to_owned())
        .unwrap_or_default()
}

pub fn allowed_resources(opts: &EvalOptions) -> String {
    let local = opts.allow_files_under.iter().map(|dir| {
        let mut text = dir.to_string_lossy().into_owned();
        if !text.ends_with('/') {
            text.push('/');
        }
        format!("^file://{}", escape_regex(&text))
    });
    std::iter::once(ALLOWED_RESOURCES.to_owned())
        .chain(local)
        .collect::<Vec<_>>()
        .join(",")
}

fn escape_regex(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if ".*+?^${}()|[]\\".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A failure worth retrying: the package or a pin could not be fetched. A newly created release can answer 404 for a
/// while.
pub fn looks_like_fetch_failure(stderr: &str) -> bool {
    static PATTERN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)Exception when making request|Cannot download package|Received unexpected status code\s*`?(404|429|5\d\d)|Unable to (resolve|connect)|timed out|Connection (refused|reset)",
        )
        .expect("the pattern is valid")
    });
    PATTERN.is_match(stderr)
}

struct Run {
    out: String,
    err: String,
    code: i32,
}

/// Starts the process. A binary that is open for writing is refused by Linux ("text file busy"), which happens for a
/// moment while an installer replaces it, so that one error is retried for up to a second.
fn spawn(command: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    retry_while_busy(50, Duration::from_millis(20), || command.spawn())
}

/// Runs `attempt`, and runs it again after `delay` for as long as it fails with "executable file busy", at most
/// `retries` more times. Any other result is returned at once.
fn retry_while_busy<T>(
    retries: u32,
    delay: Duration,
    mut attempt: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    for _ in 0..retries {
        match attempt() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(delay)
            }
            other => return other,
        }
    }
    attempt()
}

/// One pkl run. With an `expression`, pkl evaluates only that (`-x`) in the module, which it loads as the module `repl:text`,
/// so `repl:` is allowed for that run alone. The expression is the runner's own, never the consumer's.
fn once(
    config: &Path,
    cwd: &Path,
    opts: &EvalOptions,
    expression: Option<&str>,
) -> Result<Run, ContractError> {
    use std::io::Read;
    use std::process::{Command, Stdio};

    if !cwd.is_dir() {
        return Err(PklError::NotADirectory {
            cwd: cwd.to_owned(),
        }
        .into());
    }
    let mut command = Command::new(&opts.binary);
    command.args(["eval", "-f", "json"]);
    if let Some(cache) = &opts.cache_dir {
        command.arg("--cache-dir").arg(cache);
    }
    let modules = match expression {
        Some(_) => format!("{ALLOWED_MODULES},repl:"),
        None => ALLOWED_MODULES.to_owned(),
    };
    command
        .arg("--allowed-modules")
        .arg(modules)
        .arg("--allowed-resources")
        .arg(allowed_resources(opts))
        .arg("-p")
        .arg(format!(
            "scaffold.coderabbitYaml={}",
            opts.coderabbit_yaml
                .unwrap_or_else(|| cwd.join(".coderabbit.yaml").is_file())
        ))
        .arg("-p")
        .arg(format!(
            "scaffold.renovateConfig={}",
            opts.renovate_config
                .clone()
                .unwrap_or_else(|| renovate_config_in(cwd))
        ))
        .arg("-p")
        .arg(format!(
            "scaffold.workflowFiles={}",
            opts.workflow_files
                .clone()
                .unwrap_or_else(|| workflow_files(cwd, false))
                .join("\n")
        ))
        .args(expression.map(|x| ["-x", x]).into_iter().flatten())
        .arg(config)
        .current_dir(cwd)
        .envs(opts.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let binary = opts.binary.to_string_lossy();
    let mut child = spawn(&mut command).map_err(|source| {
        let binary = binary.to_string();
        if source.kind() == std::io::ErrorKind::NotFound {
            PklError::NotFound { binary }
        } else {
            PklError::Start { binary, source }
        }
    })?;
    let read = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = read(Box::new(child.stdout.take().expect("stdout is piped")));
    let err = read(Box::new(child.stderr.take().expect("stderr is piped")));
    let deadline = std::time::Instant::now() + opts.timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if std::time::Instant::now() >= deadline => {
                // The reader threads are left to end on their own: a grandchild can hold the pipes open.
                let _ = child.kill();
                let _ = child.wait();
                return Err(PklError::Timeout {
                    after: opts.timeout,
                }
                .into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(source) => {
                return Err(PklError::Wait {
                    binary: binary.to_string(),
                    source,
                }
                .into());
            }
        }
    };
    Ok(Run {
        out: out.join().unwrap_or_default(),
        err: err.join().unwrap_or_default(),
        code: status.code().unwrap_or(-1),
    })
}

/// Fails closed: after the attempts are used up a fetch problem is an error, never a pass.
///
/// # Errors
/// Returns an error when pkl cannot be started, fails or times out after the allowed attempts, or its output is not JSON.
pub fn eval_contract_json(
    config: &Path,
    cwd: &Path,
    opts: &EvalOptions,
) -> Result<serde_json::Value, ContractError> {
    let out = eval_text(config, cwd, opts, None)?;
    serde_json::from_str(&out).map_err(|e| PklError::NotJson(e).into())
}

/// The value of one expression of the config, as JSON. The expression is the runner's own, never the consumer's: `pkl eval -x`
/// prints a string raw, so the expression renders its value itself (`new JsonRenderer {}.renderValue(...)`). Read-only like the
/// contract, with the same attempts and the same refusal to read a local package that was not allowed.
///
/// # Errors
/// Returns an error when pkl cannot be started, the expression fails or times out after the allowed attempts, or its output is not JSON.
pub fn eval_expression_json(
    config: &Path,
    cwd: &Path,
    opts: &EvalOptions,
    expression: &str,
) -> Result<serde_json::Value, ContractError> {
    let out = eval_text(config, cwd, opts, Some(expression))?;
    serde_json::from_str(&out).map_err(|e| PklError::NotJson(e).into())
}

/// What pkl printed for the config, or for `expression` of it, retrying only a failed fetch.
fn eval_text(
    config: &Path,
    cwd: &Path,
    opts: &EvalOptions,
    expression: Option<&str>,
) -> Result<String, ContractError> {
    let attempts = opts.attempts.max(1);
    for attempt in 1..=attempts {
        let run = once(config, cwd, opts, expression)?;
        if run.code == 0 {
            return Ok(run.out);
        }
        let fetch = looks_like_fetch_failure(&run.err);
        if !fetch || attempt == attempts {
            // A package that needs a newer runner can fail inside pkl (a resource this runner does not allow, say) before
            // preflight sees `requires.runner`. A fetch failure is left alone: the package itself could not be loaded.
            let upgrade = if !fetch
                && let Some(runner) = &opts.runner_version
                && let Some(need) = required_runner(config, cwd, opts)
            {
                crate::preflight::older_runner(runner, &need)
            } else {
                None
            };
            return Err(PklError::Eval {
                upgrade,
                code: run.code,
                attempts: attempt,
                fetch,
                stderr: run.err.trim().to_owned(),
            }
            .into());
        }
        std::thread::sleep(opts.delay);
    }
    unreachable!("the last attempt always returns")
}

/// The runner version the package requires, read on its own. pkl evaluates only `requires.runner` of the contract, so a
/// failure elsewhere in it does not hide the requirement. `None` when that read fails too. What it returns is not checked
/// here: `older_runner` ignores anything that is not a version.
fn required_runner(config: &Path, cwd: &Path, opts: &EvalOptions) -> Option<String> {
    let run = once(config, cwd, opts, Some("output.value.requires.runner")).ok()?;
    (run.code == 0).then(|| run.out.trim().trim_matches('"').to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    fn fast() -> EvalOptions {
        EvalOptions {
            delay: Duration::from_millis(1),
            ..EvalOptions::default()
        }
    }

    /// A stand-in for pkl: a shell script with the given body.
    fn fake(dir: &Path, body: &str) -> OsString {
        let path = dir.join("fake-pkl");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.into_os_string()
    }

    fn err(result: Result<serde_json::Value, ContractError>) -> String {
        result.unwrap_err().to_string()
    }

    #[test]
    fn an_expression_is_read_with_x_and_its_json_is_returned() {
        let dir = tempfile::tempdir().unwrap();
        let body = r#"case "$*" in *"-x doctor.options"*"conf.pkl") echo '{"saw":true}';; *) echo '{"saw":false}';; esac"#;
        let opts = EvalOptions {
            binary: fake(dir.path(), body),
            ..fast()
        };
        let json = eval_expression_json(Path::new("conf.pkl"), dir.path(), &opts, "doctor.options")
            .unwrap();
        assert_eq!(json["saw"], true);
    }

    #[test]
    fn an_expression_that_fails_is_an_error_with_pkls_text() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: fake(dir.path(), "echo 'options.x is bad' >&2\nexit 1"),
            ..fast()
        };
        let error = err(eval_expression_json(
            Path::new("conf.pkl"),
            dir.path(),
            &opts,
            "doctor.builtins",
        ));
        assert!(error.contains("options.x is bad"), "{error}");
    }

    #[test]
    fn allowed_resources_lists_the_package_and_https_schemes_only_by_default() {
        assert_eq!(
            allowed_resources(&EvalOptions::default()),
            r"package:,projectpackage:,https:,^prop:(scaffold|pkl)\."
        );
    }

    #[test]
    fn a_scaffold_pkl_sees_whether_the_repository_has_a_coderabbit_file() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("conf.pkl");
        std::fs::write(
            &config,
            "output { renderer = new JsonRenderer {} }\nfound = read?(\"prop:scaffold.coderabbitYaml\")\n",
        )
        .unwrap();
        let found = |opts: &EvalOptions| {
            eval_contract_json(&config, dir.path(), opts).unwrap()["found"].clone()
        };
        assert_eq!(found(&EvalOptions::default()), "false");
        std::fs::write(dir.path().join(".coderabbit.yaml"), "x: 1\n").unwrap();
        assert_eq!(found(&EvalOptions::default()), "true");
        let forced = EvalOptions {
            coderabbit_yaml: Some(false),
            ..EvalOptions::default()
        };
        assert_eq!(found(&forced), "false");
    }

    #[test]
    fn a_scaffold_pkl_sees_which_renovate_configuration_the_repository_has() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("conf.pkl");
        std::fs::write(
            &config,
            "output { renderer = new JsonRenderer {} }\nfound = read?(\"prop:scaffold.renovateConfig\")\n",
        )
        .unwrap();
        let found = |opts: &EvalOptions| {
            eval_contract_json(&config, dir.path(), opts).unwrap()["found"].clone()
        };
        assert_eq!(found(&EvalOptions::default()), "");
        std::fs::create_dir(dir.path().join(".github")).unwrap();
        std::fs::write(dir.path().join(".github/renovate.json5"), "{}\n").unwrap();
        assert_eq!(found(&EvalOptions::default()), ".github/renovate.json5");
        std::fs::write(dir.path().join("renovate.json"), "{}\n").unwrap();
        assert_eq!(
            found(&EvalOptions::default()),
            "renovate.json",
            "Renovate reads renovate.json before .github/renovate.json5"
        );
        let forced = EvalOptions {
            renovate_config: Some(String::new()),
            ..EvalOptions::default()
        };
        assert_eq!(found(&forced), "");
    }

    #[test]
    fn only_the_scaffold_properties_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("conf.pkl");
        std::fs::write(
            &config,
            "output { renderer = new JsonRenderer {} }\nother = read?(\"prop:other\")\n",
        )
        .unwrap();
        let error = eval_contract_json(&config, dir.path(), &EvalOptions::default()).unwrap_err();
        assert!(
            error.to_string().contains("Refusing to read resource"),
            "{error}"
        );
    }

    #[test]
    fn a_local_package_folder_is_allowed_with_its_regex_characters_escaped() {
        let opts = EvalOptions {
            allow_files_under: vec![PathBuf::from("/work/a.b+c"), PathBuf::from("/other/")],
            ..EvalOptions::default()
        };
        assert_eq!(
            allowed_resources(&opts),
            r"package:,projectpackage:,https:,^prop:(scaffold|pkl)\.,^file:///work/a\.b\+c/,^file:///other/"
        );
    }

    #[test]
    fn download_and_network_problems_look_like_fetch_failures() {
        for text in [
            "Exception when making request to https://x",
            "Cannot download package",
            "Received unexpected status code `404`",
            "Received unexpected status code 503",
            "Unable to resolve host",
            "request timed out",
            "Connection refused",
        ] {
            assert!(looks_like_fetch_failure(text), "{text}");
        }
        assert!(!looks_like_fetch_failure("Type mismatch: expected String"));
        assert!(!looks_like_fetch_failure(
            "Received unexpected status code 403"
        ));
    }

    #[test]
    fn the_minimal_fixture_evaluates_to_a_contract() {
        let fixture = root().join("crates/scaffold-package-tests/fixtures/minimal/scaffold.pkl");
        let json = eval_contract_json(&fixture, &root(), &EvalOptions::default()).unwrap();
        assert_eq!(json["schemaVersion"], 4);
        assert!(json["files"].as_array().unwrap().len() >= 4);
    }

    // The two "restricted resources" tests of the TypeScript contract tests, deleted in Phase 7e (docs/ts-tooling-test-mapping.md). The fixture reads /etc/hosts.
    #[test]
    fn a_scaffold_pkl_cannot_read_arbitrary_files() {
        let fixture = root().join("crates/scaffold-package-tests/fixtures/read-file/scaffold.pkl");
        let error = eval_contract_json(&fixture, &root(), &EvalOptions::default()).unwrap_err();
        assert!(
            error.to_string().contains("Refusing to read resource"),
            "{error}"
        );
    }

    #[test]
    fn allowing_files_under_the_package_folder_does_not_open_the_rest_of_the_disk() {
        let fixture = root().join("crates/scaffold-package-tests/fixtures/read-file/scaffold.pkl");
        let opts = EvalOptions {
            allow_files_under: vec![root().join("pkl")],
            ..EvalOptions::default()
        };
        let error = eval_contract_json(&fixture, &root(), &opts).unwrap_err();
        assert!(
            error.to_string().contains("Refusing to read resource"),
            "{error}"
        );
    }

    #[test]
    fn a_path_with_non_ascii_characters_evaluates() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("café ünï");
        std::fs::create_dir(&folder).unwrap();
        let config = folder.join("conf.pkl");
        // An explicit renderer, because the restricted resource list refuses the lookup of `pkl.outputFormat`.
        std::fs::write(
            &config,
            "output { renderer = new JsonRenderer {} }\na = 1\n",
        )
        .unwrap();
        let json = eval_contract_json(&config, &folder, &EvalOptions::default()).unwrap();
        assert_eq!(json["a"], 1);
    }

    #[test]
    fn a_working_folder_that_does_not_exist_is_named_not_blamed_on_pkl() {
        let opts = fast();
        let message = err(eval_contract_json(
            Path::new("x.pkl"),
            Path::new("/no/such/folder"),
            &opts,
        ));
        assert_eq!(
            message,
            "/no/such/folder: not a directory, so pkl cannot run there"
        );
    }

    #[test]
    fn a_missing_binary_is_an_error_that_names_it() {
        let opts = EvalOptions {
            binary: OsString::from("pkl-that-does-not-exist"),
            ..fast()
        };
        let message = err(eval_contract_json(
            Path::new("x.pkl"),
            Path::new("."),
            &opts,
        ));
        assert_eq!(
            message,
            "pkl-that-does-not-exist was not found: install the pinned pkl with mise"
        );
    }

    #[test]
    fn a_run_that_takes_too_long_is_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: fake(dir.path(), "exec sleep 8"),
            timeout: Duration::from_millis(300),
            ..fast()
        };
        let started = std::time::Instant::now();
        let message = err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts));
        assert_eq!(message, "pkl eval timed out after 0.3 seconds");
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn an_ordinary_failure_is_reported_once_with_its_stderr() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: fake(dir.path(), "echo 'Type mismatch' >&2; exit 1"),
            ..fast()
        };
        assert_eq!(
            err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
            "pkl eval failed (exit 1):\nType mismatch"
        );
    }

    /// A stand-in for pkl that fails a full evaluation, as a runner that does not allow a resource the package reads
    /// would, and answers the evaluation of `requires.runner` alone with `need`. Every call is logged to `log`.
    fn needs(dir: &Path, need: &str) -> OsString {
        let log = dir.join("log");
        fake(
            dir,
            &format!(
                "echo \"$*\" >> '{}'\ncase \"$*\" in *'-x output.value.requires.runner'*) printf '{need}'; exit 0;; esac\necho 'Refusing to read resource `prop:scaffold.x`' >&2; exit 1",
                log.display()
            ),
        )
    }

    fn calls(dir: &Path) -> usize {
        std::fs::read_to_string(dir.join("log"))
            .unwrap_or_default()
            .lines()
            .count()
    }

    #[test]
    fn a_failure_on_a_package_that_needs_a_newer_runner_says_to_upgrade_the_runner_first() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: needs(dir.path(), "0.6.0"),
            runner_version: Some("0.5.0".to_owned()),
            ..fast()
        };
        assert_eq!(
            err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
            "runner 0.5.0 is older than the 0.6.0 this package requires, upgrade the runner\npkl eval failed (exit 1):\nRefusing to read resource `prop:scaffold.x`"
        );
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        let runs: Vec<&str> = log.lines().collect();
        assert_eq!(runs.len(), 2, "{log}");
        // Only the read of the requirement may load the `-x` expression, which pkl names `repl:text`.
        assert!(
            runs[0].contains("--allowed-modules pkl:,file:,package:,projectpackage: --"),
            "{log}"
        );
        assert!(
            !runs[0].contains("repl:") && !runs[0].contains("-x"),
            "{log}"
        );
        assert!(
            runs[1].contains("--allowed-modules pkl:,file:,package:,projectpackage:,repl: --"),
            "{log}"
        );
        assert!(
            runs[1].ends_with("-x output.value.requires.runner x.pkl"),
            "{log}"
        );
    }

    #[test]
    fn a_failure_with_a_runner_that_meets_the_requirement_is_reported_as_it_is() {
        for runner in ["0.6.0", "0.7.0"] {
            let dir = tempfile::tempdir().unwrap();
            let opts = EvalOptions {
                binary: needs(dir.path(), "0.6.0"),
                runner_version: Some(runner.to_owned()),
                ..fast()
            };
            assert_eq!(
                err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
                "pkl eval failed (exit 1):\nRefusing to read resource `prop:scaffold.x`",
                "{runner}"
            );
        }
    }

    #[test]
    fn a_failure_whose_requirement_cannot_be_read_either_is_reported_as_it_is() {
        for need in ["", "soon"] {
            let dir = tempfile::tempdir().unwrap();
            let opts = EvalOptions {
                binary: needs(dir.path(), need),
                runner_version: Some("0.5.0".to_owned()),
                ..fast()
            };
            assert_eq!(
                err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
                "pkl eval failed (exit 1):\nRefusing to read resource `prop:scaffold.x`",
                "{need:?}"
            );
        }
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: fake(dir.path(), "echo 'Type mismatch' >&2; exit 1"),
            runner_version: Some("0.5.0".to_owned()),
            ..fast()
        };
        assert_eq!(
            err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
            "pkl eval failed (exit 1):\nType mismatch"
        );
    }

    #[test]
    fn the_requirement_is_read_separately_only_after_a_failure_and_with_a_runner_version() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: needs(dir.path(), "0.6.0"),
            ..fast()
        };
        assert_eq!(
            err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
            "pkl eval failed (exit 1):\nRefusing to read resource `prop:scaffold.x`"
        );
        assert_eq!(calls(dir.path()), 1);

        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let opts = EvalOptions {
            binary: fake(
                dir.path(),
                &format!(
                    "echo \"$*\" >> '{}'; echo '{{\"ok\": true}}'",
                    log.display()
                ),
            ),
            runner_version: Some("0.5.0".to_owned()),
            ..fast()
        };
        assert_eq!(
            eval_contract_json(Path::new("x.pkl"), dir.path(), &opts).unwrap()["ok"],
            true
        );
        assert_eq!(calls(dir.path()), 1);
    }

    #[test]
    fn a_fetch_failure_does_not_read_the_requirement_separately() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let body = format!(
            "echo \"$*\" >> '{}'; echo 'Cannot download package' >&2; exit 1",
            log.display()
        );
        let opts = EvalOptions {
            binary: fake(dir.path(), &body),
            attempts: 2,
            runner_version: Some("0.5.0".to_owned()),
            ..fast()
        };
        assert_eq!(
            err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
            "pkl eval failed (exit 1) after 2 attempts, failing closed:\nCannot download package"
        );
        assert_eq!(calls(dir.path()), 2);
    }

    #[test]
    fn the_requirement_is_read_even_when_the_rest_of_the_contract_cannot_be_evaluated() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("scaffold.pkl");
        std::fs::write(
            &config,
            "output {\n  renderer = new JsonRenderer {}\n  value = new Dynamic {\n    files = read(\"prop:other\")\n    requires = new Dynamic { runner = \"9.9.9\" }\n  }\n}\n",
        )
        .unwrap();
        let opts = EvalOptions {
            runner_version: Some("0.5.0".to_owned()),
            ..EvalOptions::default()
        };
        let message = err(eval_contract_json(&config, dir.path(), &opts));
        assert!(
            message.starts_with(
                "runner 0.5.0 is older than the 9.9.9 this package requires, upgrade the runner\npkl eval failed (exit 1):\n"
            ),
            "{message}"
        );
        assert!(message.contains("Refusing to read resource"), "{message}");
    }

    #[test]
    fn the_package_requirement_is_found_where_the_separate_read_looks_for_it() {
        let fixture = root().join("crates/scaffold-package-tests/fixtures/minimal/scaffold.pkl");
        let need = required_runner(&fixture, &root(), &EvalOptions::default());
        let json = eval_contract_json(&fixture, &root(), &EvalOptions::default()).unwrap();
        assert_eq!(need.as_deref(), json["requires"]["runner"].as_str());
        assert!(need.is_some());
    }

    #[test]
    fn a_fetch_failure_is_retried_then_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let count = dir.path().join("count");
        let body = format!(
            "echo x >> '{}'; echo 'Cannot download package' >&2; exit 1",
            count.display()
        );
        let opts = EvalOptions {
            binary: fake(dir.path(), &body),
            attempts: 3,
            ..fast()
        };
        let message = err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts));
        assert_eq!(
            message,
            "pkl eval failed (exit 1) after 3 attempts, failing closed:\nCannot download package"
        );
        assert_eq!(std::fs::read_to_string(count).unwrap().lines().count(), 3);
    }

    #[test]
    fn a_run_killed_by_a_signal_reports_exit_minus_one() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: fake(dir.path(), "kill -9 $$"),
            ..fast()
        };
        assert_eq!(
            err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
            "pkl eval failed (exit -1):\n"
        );
    }

    #[test]
    fn a_fetch_failure_that_clears_on_a_later_attempt_succeeds() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("seen");
        let body = format!(
            "if [ -f '{0}' ]; then echo '{{\"ok\":true}}'; else touch '{0}'; echo 'Cannot download package' >&2; exit 1; fi",
            marker.display()
        );
        let opts = EvalOptions {
            binary: fake(dir.path(), &body),
            attempts: 2,
            ..fast()
        };
        assert_eq!(
            eval_contract_json(Path::new("x.pkl"), dir.path(), &opts).unwrap()["ok"],
            true
        );
    }

    fn busy() -> std::io::Error {
        std::io::Error::from(std::io::ErrorKind::ExecutableFileBusy)
    }

    #[test]
    fn a_busy_start_is_retried_until_it_works() {
        let mut calls = 0;
        let result = retry_while_busy(5, Duration::ZERO, || {
            calls += 1;
            if calls <= 5 { Err(busy()) } else { Ok(calls) }
        });
        assert_eq!(
            result.unwrap(),
            6,
            "five busy answers use all five retries, the sixth call is the last"
        );
    }

    #[test]
    fn a_start_that_stays_busy_gives_up_after_the_retries() {
        let mut calls = 0;
        let result: std::io::Result<()> = retry_while_busy(5, Duration::ZERO, || {
            calls += 1;
            Err(busy())
        });
        assert_eq!(
            result.unwrap_err().kind(),
            std::io::ErrorKind::ExecutableFileBusy
        );
        assert_eq!(calls, 6);
    }

    #[test]
    fn any_other_error_is_returned_at_once() {
        let mut calls = 0;
        let result: std::io::Result<()> = retry_while_busy(5, Duration::ZERO, || {
            calls += 1;
            Err(std::io::Error::from(std::io::ErrorKind::NotFound))
        });
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::NotFound);
        assert_eq!(calls, 1);
    }

    #[test]
    fn a_success_is_returned_at_once() {
        let mut calls = 0;
        let result = retry_while_busy(5, Duration::from_secs(60), || {
            calls += 1;
            Ok::<_, std::io::Error>(7)
        });
        assert_eq!((result.unwrap(), calls), (7, 1));
    }

    #[test]
    fn a_binary_that_is_briefly_busy_is_started_once_it_is_free() {
        // Linux refuses to run a file that is open for writing ("text file busy"). That happens for a moment when an
        // installer is still replacing the binary, and in tests when another thread forks while a script is written.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fake-pkl");
        std::fs::write(&path, "#!/bin/sh\necho '{\"ok\":true}'\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let writer = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(writer);
        });
        let opts = EvalOptions {
            binary: path.into_os_string(),
            ..fast()
        };
        assert_eq!(
            eval_contract_json(Path::new("x.pkl"), dir.path(), &opts).unwrap()["ok"],
            true
        );
        release.join().unwrap();
    }

    #[test]
    fn output_that_is_not_json_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EvalOptions {
            binary: fake(dir.path(), "echo not json"),
            ..fast()
        };
        assert_eq!(
            err(eval_contract_json(Path::new("x.pkl"), dir.path(), &opts)),
            "pkl eval did not print JSON"
        );
    }

    #[test]
    fn the_flags_restrict_modules_and_resources() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("args");
        let body = format!("echo \"$@\" > '{}'; echo '{{}}'", log.display());
        let opts = EvalOptions {
            binary: fake(dir.path(), &body),
            cache_dir: Some(PathBuf::from("/cache")),
            ..fast()
        };
        eval_contract_json(Path::new("conf.pkl"), dir.path(), &opts).unwrap();
        assert_eq!(
            std::fs::read_to_string(log).unwrap().trim(),
            "eval -f json --cache-dir /cache --allowed-modules pkl:,file:,package:,projectpackage: --allowed-resources package:,projectpackage:,https:,^prop:(scaffold|pkl)\\. -p scaffold.coderabbitYaml=false -p scaffold.renovateConfig= -p scaffold.workflowFiles= conf.pkl"
        );
    }

    #[test]
    fn an_error_keeps_the_cause_it_has_as_its_source() {
        use std::error::Error as _;
        let denied = || std::io::Error::other("denied");
        let start = PklError::Start {
            binary: "pkl".to_owned(),
            source: denied(),
        };
        assert_eq!(start.to_string(), "could not start pkl: denied");
        assert_eq!(start.source().unwrap().to_string(), "denied");
        let wait = PklError::Wait {
            binary: "pkl".to_owned(),
            source: denied(),
        };
        assert_eq!(wait.to_string(), "could not wait for pkl: denied");
        assert_eq!(wait.source().unwrap().to_string(), "denied");
        let json = PklError::NotJson(serde_json::from_str::<u8>("x").expect_err("not a number"));
        assert!(json.source().unwrap().is::<serde_json::Error>());
        let timeout = PklError::Timeout {
            after: Duration::from_secs(2),
        };
        assert!(timeout.source().is_none());
    }
}
