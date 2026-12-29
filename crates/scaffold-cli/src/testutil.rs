//! Helpers for the tests of more than one command.

use std::path::{Path, PathBuf};

use super::{Env, Flags, Prompt, cli, run, run_with_env};

pub fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// Parses a command line in the test working directory, the way the runner would.
fn parse(items: &[&str]) -> cli::Invocation {
    cli::parse_for_test(items, Path::new("/work")).unwrap()
}

pub fn flags(items: &[&str]) -> Flags {
    match parse(items) {
        cli::Invocation::Contract { flags, .. }
        | cli::Invocation::Render { flags, .. }
        | cli::Invocation::Check { flags, .. }
        | cli::Invocation::Doctor { flags, .. }
        | cli::Invocation::Builtins { flags, .. }
        | cli::Invocation::Telemetry { flags, .. }
        | cli::Invocation::Detach { flags }
        | cli::Invocation::Latest { flags }
        | cli::Invocation::Freshness { flags }
        | cli::Invocation::Upgrade { flags, .. }
        | cli::Invocation::Init { flags }
        | cli::Invocation::Migrate { flags } => flags,
        other => panic!("no flags for {other:?}"),
    }
}

/// Runs the command line and returns (exit code, stdout, stderr).
pub fn go(items: &[&str], cwd: &Path) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args(items), cwd, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

pub fn go_env(items: &[&str], env: &Env, cwd: &Path) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_with_env(&args(items), cwd, env, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

pub fn here() -> PathBuf {
    PathBuf::from("/work")
}

// The commands below run the real pkl against the fixtures of the TypeScript runner.
pub fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

pub fn package() -> String {
    checkout().join("pkl").display().to_string()
}

pub fn git(root: &Path, items: &[&str]) {
    let mut command = std::process::Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@e.invalid"])
        .args(items);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    assert!(command.output().unwrap().status.success(), "git {items:?}");
}

pub fn init_answering(
    dir: &Path,
    extra: &[&str],
    prompt: Option<Prompt>,
    runner_exe: Option<PathBuf>,
) -> (i32, String, String) {
    let (package, root) = (package(), dir.display().to_string());
    let mut items = vec![
        "init",
        "--root",
        root.as_str(),
        "--allow-local-package",
        package.as_str(),
    ];
    items.extend_from_slice(extra);
    let env = Env {
        prompt,
        runner_exe,
        github_repository: Some("o/r".to_owned()),
        ..Env::default()
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_with_env(&args(&items), &here(), &env, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).expect("utf-8"),
        String::from_utf8(err).expect("utf-8"),
    )
}

pub fn in_project(command: &str, extra: &[&str], dir: &Path) -> (i32, String, String) {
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

pub const KNOWN_BAD_PATH: &str = "/known-bad.json";

/// Answers each path with its canned status and body, for as long as the test runs. The text of every request is
/// kept, lower-cased, so a test can look at the headers that were sent.
pub struct Stub {
    pub base: String,
    requests: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Stub {
    /// The text of the requests that were made for `path`, in order.
    pub fn requests_for(&self, path: &str) -> Vec<String> {
        let prefix = format!("get {path} ");
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.starts_with(&prefix))
            .cloned()
            .collect()
    }
}

pub fn stub(routes: Vec<(&'static str, u16, String)>) -> Stub {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = requests.clone();
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let mut request = Vec::new();
            let mut buffer = [0u8; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buffer[..n]),
                }
            }
            let text = String::from_utf8_lossy(&request).to_lowercase();
            let path = text.split_whitespace().nth(1).unwrap_or("/").to_owned();
            seen.lock().unwrap().push(text.clone());
            let (status, body) = routes
                .iter()
                .find(|(route, _, _)| *route == path)
                .map_or((404, "no route".to_owned()), |(_, status, body)| {
                    (*status, body.clone())
                });
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    Stub { base, requests }
}
