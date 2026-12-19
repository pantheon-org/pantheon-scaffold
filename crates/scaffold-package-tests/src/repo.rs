//! Temporary repositories and git for the tests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// An empty temporary directory, removed when it is dropped.
///
/// # Panics
///
/// Panics when the temporary directory cannot be created.
pub fn temp_dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("scaffold-test-")
        .tempdir()
        .expect("a temporary directory")
}

/// Prepares a command that runs git, or a script that does, so that git sees only the test's own repository and configuration.
/// The `GIT_*` variables are removed, so a hook or a worktree environment cannot redirect it. The global and system configuration
/// files are not read, so a developer's settings cannot change what a test sees, as `tests/shell/test_helper.bash` does for the bats
/// tests. `core.excludesFile` is set to `/dev/null` through the environment, so the default ignore file
/// (`$XDG_CONFIG_HOME/git/ignore`) cannot hide a file from git or from a script that runs it.
pub fn isolate_git(command: &mut Command) -> &mut Command {
    for (key, _) in std::env::vars() {
        if key.starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.excludesFile")
        .env("GIT_CONFIG_VALUE_0", "/dev/null")
}

/// Runs git in a directory isolated by [`isolate_git`]. Returns stdout.
///
/// # Panics
///
/// Panics when git cannot be run or exits non-zero.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args);
    isolate_git(&mut command);
    let output = command.output().expect("git runs");
    assert!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// A temporary directory that is a git repository on `main`.
pub fn git_init() -> tempfile::TempDir {
    let dir = temp_dir();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    dir
}

pub fn commit_all(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

/// The file modes git has in its index, by path.
///
/// # Panics
///
/// Panics when git fails, or when an entry of `git ls-files -s` has no tab or no mode.
pub fn modes(dir: &Path) -> BTreeMap<String, String> {
    git(dir, &["ls-files", "-s"])
        .lines()
        .map(|line| {
            let (meta, path) = line.split_once('\t').expect("a tab before the path");
            let mode = meta.split(' ').next().expect("a mode");
            (path.to_owned(), mode.to_owned())
        })
        .collect()
}

/// A fresh clone of a repository, in a temporary directory that is kept as long as the first value of the pair.
pub fn clone_of(source: &Path) -> (tempfile::TempDir, PathBuf) {
    let holder = temp_dir();
    let target = holder.path().join("clone");
    git(
        source,
        &[
            "clone",
            "-q",
            &source.to_string_lossy(),
            &target.to_string_lossy(),
        ],
    );
    (holder, target)
}

/// The files git tracks in the repository, relative to its root, leaving out `archive/`.
pub fn tracked_files() -> Vec<String> {
    let root = crate::pkg::root();
    git(&root, &["ls-files", "-z"])
        .split('\0')
        .filter(|f| !f.is_empty() && !f.starts_with("archive/"))
        .map(str::to_owned)
        .collect()
}

/// Writes a file under a directory, making the folders it needs.
///
/// # Panics
///
/// Panics when `rel` has no parent folder, or when the folders or the file cannot be created.
pub fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().expect("a parent folder")).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Reads a file under a directory, named relative to it.
///
/// # Panics
///
/// Panics when the file cannot be read.
pub fn get(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub fn has(root: &Path, rel: &str) -> bool {
    root.join(rel).exists()
}

/// A temporary directory that is a git repository with one commit of every file given.
pub fn git_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = git_init();
    for (rel, text) in files {
        put(dir.path(), rel, text);
    }
    commit_all(dir.path(), "init");
    dir
}

/// Writes an executable script and waits until it can be run. Running a file fails with ETXTBSY ("text file busy") while any process
/// still holds it open for writing, and a test thread that forks at the wrong moment holds a copy of the descriptor until its own exec. So
/// the script gets a guard line that makes a probe run exit at once, and the probe is repeated until it is no longer refused.
///
/// # Panics
///
/// Panics when `body` has no newline after its shebang line, when the script cannot be written or made executable, when the probe fails for a reason other than ETXTBSY, or when it stays busy after 500 attempts.
pub fn write_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;
    let (shebang, rest) = body
        .split_once('\n')
        .expect("a script starts with a shebang line");
    std::fs::write(
        path,
        format!("{shebang}\n[ -z \"${{SCRIPT_PROBE:-}}\" ] || exit 0\n{rest}"),
    )
    .unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    for _ in 0..500 {
        let probe = Command::new(path)
            .env("SCRIPT_PROBE", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match probe {
            Err(e) if e.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            other => {
                other.unwrap();
                return;
            }
        }
    }
    panic!("{} stayed busy for five seconds", path.display());
}

#[cfg(test)]
mod tests {
    use super::{git_init, isolate_git, put, temp_dir};
    use std::path::Path;
    use std::process::{Command, Output};

    /// A home folder whose global git configuration ignores `.agents/` and names a user, and whose default ignore file
    /// (`$XDG_CONFIG_HOME/git/ignore`) ignores `notes/`: what a developer's machine can hold.
    fn hostile_home() -> tempfile::TempDir {
        let home = temp_dir();
        let ignore = home.path().join("global-ignore");
        put(home.path(), "global-ignore", ".agents/\n");
        put(
            home.path(),
            ".gitconfig",
            &format!(
                "[core]\n\texcludesFile = {}\n[user]\n\tname = leaked\n",
                ignore.display()
            ),
        );
        put(home.path(), ".config/git/ignore", "notes/\n");
        home
    }

    fn isolated_git(repo: &Path, home: &Path, args: &[&str]) -> Output {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(repo)
            .args(args)
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home.join(".config"));
        isolate_git(&mut command).output().expect("git runs")
    }

    #[test]
    fn an_isolated_git_sees_files_the_global_and_the_default_ignore_files_would_hide() {
        let repo = git_init();
        put(repo.path(), ".agents/README.md", "kept\n");
        put(repo.path(), "notes/todo.md", "kept\n");
        let home = hostile_home();
        let status = isolated_git(
            repo.path(),
            home.path(),
            &["status", "--porcelain", "--untracked-files=all"],
        );
        assert_eq!(
            String::from_utf8_lossy(&status.stdout),
            "?? .agents/README.md\n?? notes/todo.md\n"
        );
    }

    #[test]
    fn an_isolated_git_reads_no_global_configuration() {
        let repo = git_init();
        let home = hostile_home();
        let name = isolated_git(repo.path(), home.path(), &["config", "user.name"]);
        assert_eq!(String::from_utf8_lossy(&name.stdout), "");
        assert_eq!(name.status.code(), Some(1));
    }
}
