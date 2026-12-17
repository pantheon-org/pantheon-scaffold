//! The git program the worktrees command runs: `git` unless `SCAFFOLD_GIT` names another, so a test can stand in a wrapper
//! that fails one subcommand. Every call is an argument array run in a directory; no shell sees any of it.

use std::path::Path;
use std::process::Command;

/// A git program.
#[derive(Debug, Clone)]
pub(crate) struct Git {
    program: String,
}

impl Git {
    pub(crate) fn from_env() -> Self {
        Self {
            program: std::env::var("SCAFFOLD_GIT").unwrap_or_else(|_| "git".to_owned()),
        }
    }

    fn command(&self, cwd: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        // A hook exports these, and they would point every call at the repository that is pushing.
        command
            .args(args)
            .current_dir(cwd)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        command
    }

    /// The standard output of `git <args>` run in `cwd`, without its trailing line break.
    pub(crate) fn run(&self, cwd: &Path, args: &[&str]) -> Result<String, String> {
        let output = self
            .command(cwd, args)
            .output()
            .map_err(|e| format!("running {} {}: {e}", self.program, args.join(" ")))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout)
                .trim_end()
                .to_owned());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr.trim();
        Err(if reason.is_empty() {
            format!("git {} exited with {}", args.join(" "), output.status)
        } else {
            reason.to_owned()
        })
    }

    /// Whether `git <args>` exits 0 (true) or 1 (false), for the commands that answer yes or no that way. Any other exit
    /// is a failure of the command, not an answer.
    pub(crate) fn succeeds(&self, cwd: &Path, args: &[&str]) -> Result<bool, String> {
        let output = self
            .command(cwd, args)
            .output()
            .map_err(|e| format!("running {} {}: {e}", self.program, args.join(" ")))?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(format!(
                "git {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            )),
        }
    }
}
