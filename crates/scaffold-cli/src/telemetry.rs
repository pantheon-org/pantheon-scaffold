//! Printing the adoption report: the runner runs the `telemetry` Builtin's own script with `--print`, so what is shown is what the
//! job would send. The script calls the runner back for `doctor` and `check`, through a small wrapper that carries this run's root
//! and package source.

use std::path::{Path, PathBuf};
use std::process::Command;

use scaffold_core::telemetry::{EMBEDDED_SCRIPT, SCRIPT, repository_of};

use super::config::{config_path, eval_options, load_contract};
use super::{EXIT_OK, Env, Flags, Io, resolve, telemetry};

/// What the report is built from.
pub(crate) struct Request<'a> {
    pub(crate) config: &'a Path,
    pub(crate) root: &'a Path,
    pub(crate) runner: &'a Path,
    /// The flags the runner's own calls need besides `--root`, such as `--allow-local-package <dir>`.
    pub(crate) source: Vec<String>,
    pub(crate) repository: Option<String>,
    /// The script the config renders, when it renders one.
    pub(crate) rendered: Option<&'a str>,
    /// The Builtins the config does not leave out.
    pub(crate) builtins: Vec<String>,
}

fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// `owner/name` of the `origin` remote.
pub(super) fn origin(root: &Path) -> Option<String> {
    repository_of(&git(root, &["remote", "get-url", "origin"])?)
}

/// What a git command prints in `root`, trimmed, or `None` when git cannot be started.
pub(super) fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn wrapper(request: &Request<'_>) -> String {
    let words: Vec<String> = [
        request.runner.display().to_string(),
        "--root".to_owned(),
        request.root.display().to_string(),
    ]
    .into_iter()
    .chain(request.source.iter().cloned())
    .map(|w| quoted(&w))
    .collect();
    // The command name comes first, then the flags of this run, then what the script passed.
    format!(
        "#!/usr/bin/env bash\ncommand=$1\nshift\nexec {} \"$command\" {} \"$@\"\n",
        words[0],
        words[1..].join(" ")
    )
}

fn write_executable(path: &Path, text: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{} could not be written: {e}", path.display());
    std::fs::write(path, text).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(failed)?;
    }
    Ok(())
}

/// The report as the script prints it.
pub(crate) fn payload(request: &Request<'_>) -> Result<String, String> {
    let repository = request
        .repository
        .clone()
        .or_else(|| origin(request.root))
        .ok_or("the repository has no GitHub `origin` remote; set GITHUB_REPOSITORY=owner/name")?;
    let scratch = tempfile::tempdir().map_err(|e| format!("no temporary folder: {e}"))?;
    let runner: PathBuf = scratch.path().join("runner.sh");
    let script = scratch.path().join(
        Path::new(SCRIPT)
            .file_name()
            .expect("the script path names a file"),
    );
    write_executable(&runner, &wrapper(request))?;
    write_executable(&script, request.rendered.unwrap_or(EMBEDDED_SCRIPT))?;
    let output = Command::new("bash")
        .arg(&script)
        .arg("--print")
        .current_dir(request.root)
        .env("PANTHEON_SCAFFOLD", &runner)
        .env("SCAFFOLD_PKL", request.config)
        .env_remove("SCAFFOLD_MANIFEST")
        .env("GITHUB_REPOSITORY", repository)
        .env("BUILTINS", request.builtins.join(" "))
        .output()
        .map_err(|e| format!("bash could not be run: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "the report script failed (it needs bash and jq): {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

/// The report this repository would send, built by the Builtin's script.
fn report_payload(
    config: &Path,
    flags: &Flags,
    env: &Env,
    contract: &scaffold_core::contract::Contract,
) -> Result<String, String> {
    let wrapped = "new JsonRenderer { omitNullProperties = false }.renderValue(doctor.builtins)";
    let builtins = scaffold_core::pkl::eval_expression_json(
        config,
        &flags.root,
        &eval_options(flags),
        wrapped,
    )
    .map_err(|e| e.to_string())?;
    let builtins = builtins
        .as_object()
        .map(|all| {
            all.iter()
                .filter(|(_, present)| present.as_bool() == Some(true))
                .map(|(name, _)| name.clone())
                .collect()
        })
        .unwrap_or_default();
    let mut source = Vec::new();
    for dir in &flags.local {
        source.push("--allow-local-package".to_owned());
        source.push(dir.display().to_string());
    }
    if let Some(dir) = &flags.cache_dir {
        source.push("--cache-dir".to_owned());
        source.push(dir.display().to_string());
    }
    telemetry::payload(&telemetry::Request {
        config,
        root: &flags.root,
        runner: env
            .runner_exe
            .as_deref()
            .ok_or("the runner does not know its own path")?,
        source,
        repository: env.github_repository.clone(),
        rendered: contract
            .files
            .iter()
            .find(|f| f.path == scaffold_core::telemetry::SCRIPT)
            .and_then(|f| f.content.as_deref()),
        builtins,
    })
}

/// After `telemetry` is first turned on: what the job will send, before it has run. A report that cannot be built here is said
/// and fails nothing, because the files are already written.
pub(super) fn show_first_report(
    config: &Path,
    flags: &Flags,
    env: &Env,
    contract: &scaffold_core::contract::Contract,
    io: &mut Io,
) {
    if !contract
        .files
        .iter()
        .any(|f| f.path == scaffold_core::telemetry::WORKFLOW)
    {
        return;
    }
    match report_payload(config, flags, env, contract) {
        Ok(report) => {
            io.say("telemetry is on. The report this repository will send:");
            io.say(&report);
        }
        Err(problem) => io.say(&format!(
            "telemetry is on. The report could not be built here ({problem}); `pantheon-scaffold telemetry --print` shows it"
        )),
    }
}

/// `telemetry`: what is sent, and with `--print` this repository's report. It sends nothing.
pub(super) fn run_telemetry(
    config: Option<&String>,
    cwd: &Path,
    flags: &Flags,
    env: &Env,
    io: &mut Io,
) -> Result<i32, String> {
    if !flags.print {
        io.say(scaffold_core::telemetry::DISCLOSURE);
        return Ok(EXIT_OK);
    }
    let path = resolve(cwd, &config_path(config, cwd, &flags.root)?);
    let contract = load_contract(&path.display().to_string(), cwd, flags)?;
    io.say(&report_payload(&path, flags, env, &contract)?);
    Ok(EXIT_OK)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::run_with_env;
    use crate::testutil::{args, here, init_answering, package};
    use scaffold_core::relocate::NEW_CONFIG;

    fn git(dir: &Path, args: &[&str]) {
        let done = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .output()
            .expect("git runs");
        assert!(done.status.success(), "{args:?}");
    }

    fn request<'a>(root: &'a Path, runner: &'a Path, repository: Option<&str>) -> Request<'a> {
        Request {
            config: Path::new("a config.pkl"),
            root,
            runner,
            source: vec!["--allow-local-package".to_owned(), "it's here".to_owned()],
            repository: repository.map(str::to_owned),
            rendered: None,
            builtins: vec!["mise".to_owned(), "telemetry".to_owned()],
        }
    }

    #[test]
    fn the_script_is_run_with_the_runner_wrapped_to_carry_the_root_and_the_source() {
        let root = tempfile::tempdir().expect("a folder");
        let runner = root.path().join("runner");
        write_executable(
            &runner,
            "#!/bin/sh\necho \"$@\" >>calls\n[ \"$1\" = doctor ] && echo '{}'\nexit 0\n",
        )
        .expect("write");
        let report = payload(&request(root.path(), &runner, Some("o/r"))).expect("a report");
        assert!(report.contains("\"repository\": \"o/r\""), "{report}");
        assert!(report.contains("\"telemetry\""), "{report}");
        let calls = std::fs::read_to_string(root.path().join("calls")).expect("calls");
        let flags = format!(
            "--root {} --allow-local-package it's here a config.pkl",
            root.path().display()
        );
        assert_eq!(calls, format!("doctor {flags} --json\ncheck {flags}\n"));
    }

    #[test]
    fn the_rendered_script_is_the_one_run_and_its_failure_is_said() {
        let root = tempfile::tempdir().expect("a folder");
        let mut asked = request(root.path(), Path::new("unused"), Some("o/r"));
        asked.rendered = Some("echo \"rendered $1 $BUILTINS\"\n");
        assert_eq!(
            payload(&asked).as_deref(),
            Ok("rendered --print mise telemetry")
        );
        asked.rendered = Some("echo broken >&2\nexit 1\n");
        let problem = payload(&asked).expect_err("a failure");
        assert!(problem.ends_with("broken"), "{problem}");
    }

    #[test]
    fn the_repository_comes_from_origin_when_nothing_names_it() {
        let root = tempfile::tempdir().expect("a folder");
        git(root.path(), &["init", "-q"]);
        let mut asked = request(root.path(), Path::new("unused"), None);
        asked.rendered = Some("echo \"$GITHUB_REPOSITORY\"\n");
        let problem = payload(&asked).expect_err("no origin");
        assert!(problem.contains("set GITHUB_REPOSITORY"), "{problem}");
        git(
            root.path(),
            &["remote", "add", "origin", "git@github.com:o/n.git"],
        );
        assert_eq!(payload(&asked).as_deref(), Ok("o/n"));
    }

    /// A runner that answers the two calls the report script makes.
    #[cfg(unix)]
    fn fake_runner(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("fake-runner");
        std::fs::write(
            &path,
            "#!/bin/sh\n[ \"$1\" = doctor ] && echo '{\"runner\":\"9.9.9\",\"leftOut\":[]}'\nexit 0\n",
        )
        .expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    #[cfg(unix)]
    #[test]
    fn the_report_is_shown_when_telemetry_is_turned_on_and_by_the_telemetry_command() {
        let tools = tempfile::tempdir().expect("a folder");
        let dir = tempfile::tempdir().expect("a folder");
        let runner = fake_runner(tools.path());
        let (code, out, err) = init_answering(
            dir.path(),
            &["--write", "--telemetry"],
            None,
            Some(runner.clone()),
        );
        assert_eq!(code, EXIT_OK, "{err}");
        assert!(
            out.contains("The report this repository will send:"),
            "{out}"
        );
        assert!(out.contains("\"repository\": \"o/r\""), "{out}");
        assert!(out.contains("\"telemetry\""), "{out}");

        let env = Env {
            runner_exe: Some(runner),
            github_repository: Some("o/r".to_owned()),
            ..Env::default()
        };
        let (package, root) = (package(), dir.path().display().to_string());
        let run = |items: &[&str]| {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = run_with_env(&args(items), &here(), &env, &mut out, &mut err);
            (
                code,
                String::from_utf8(out).expect("utf-8"),
                String::from_utf8(err).expect("utf-8"),
            )
        };
        let source = [
            "--root",
            root.as_str(),
            "--allow-local-package",
            package.as_str(),
        ];
        let (code, out, err) = run(&[&["telemetry", "--print"][..], &source].concat());
        assert_eq!(code, EXIT_OK, "{err}");
        assert!(
            out.starts_with('{') && out.contains("\"runner_version\": \"9.9.9\""),
            "{out}"
        );
        assert!(
            !out.contains("\"rust-ci\""),
            "a left-out Builtin is not present: {out}"
        );
        let (code, out, _) = run(&["telemetry"]);
        assert_eq!(code, EXIT_OK);
        assert!(out.starts_with("telemetry, when on,"), "{out}");

        // `render` shows it the first time only.
        let workflow = dir.path().join(scaffold_core::telemetry::WORKFLOW);
        std::fs::remove_file(&workflow).expect("remove");
        let config = dir.path().join(NEW_CONFIG).display().to_string();
        let render = [&["render", config.as_str()][..], &source].concat();
        let (code, out, err) = run(&render);
        assert_eq!(code, EXIT_OK, "{err}");
        assert!(
            out.contains("The report this repository will send:"),
            "{out}"
        );
        let (_, out, _) = run(&render);
        assert!(!out.contains("The report"), "{out}");
    }
}
