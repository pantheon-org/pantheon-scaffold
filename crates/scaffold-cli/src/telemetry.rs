//! Printing the adoption report: the runner runs the `telemetry` Builtin's own script with `--print`, so what is shown is what the
//! job would send. The script calls the runner back for `doctor` and `check`, through a small wrapper that carries this run's root
//! and package source.

use std::path::{Path, PathBuf};
use std::process::Command;

use scaffold_core::telemetry::{EMBEDDED_SCRIPT, SCRIPT, repository_of};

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
fn origin(root: &Path) -> Option<String> {
    let output = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .current_dir(root)
        .output()
        .ok()?;
    repository_of(&String::from_utf8_lossy(&output.stdout))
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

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
}
