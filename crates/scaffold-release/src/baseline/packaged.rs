//! Builds the package from a tree's `pkl/` folder, serves it locally in place of GitHub, renders the full composition through the package URI
//! for a few option sets, and compares each with the folder render of the same tree. Ported from
//! `runner/scripts/builtins-baseline/packaged.ts`.
//!
//! Checks: (1) every file under `pkl/` except the `tests` folders is in the package zip and no `tests` folder leaked in, (2) the
//! packaged contract equals the folder contract (`packageUri` aside), so `read()` of a submodule's assets and the types of `Config.*`
//! work from a package URI. This is a local zip, not the published package: the true `package://` path is proven only by
//! `verify-release` at the next release.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::json::sort_like_javascript;

/// The files under a folder, relative to `base`.
fn walk(base: &Path, dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                found.extend(walk(base, &path));
            } else {
                found.push(
                    path.strip_prefix(base)
                        .expect("under base")
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    found
}

fn percent_decode(text: &str) -> String {
    let hex = |b: u8| char::from(b).to_digit(16);
    let mut out = Vec::new();
    let mut rest = text.as_bytes().iter();
    while let Some(byte) = rest.next() {
        let escaped = match rest.as_slice() {
            [high, low, ..] if *byte == b'%' => hex(*high).zip(hex(*low)),
            _ => None,
        };
        if let Some((high, low)) = escaped {
            out.push(u8::try_from(high * 16 + low).expect("two hex digits make one byte"));
            rest.nth(1);
        } else {
            out.push(*byte);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The bytes of the regular file called `name` directly in `folder`. A name that is a path (`..`, one with a separator, or an absolute
/// one) is refused, and nothing but a regular file is read: reading a named pipe would block.
fn served(folder: &Path, name: &str) -> Option<Vec<u8>> {
    if Path::new(name).file_name() != Some(std::ffi::OsStr::new(name)) {
        return None;
    }
    let file = folder.join(name);
    if !file.is_file() {
        return None;
    }
    std::fs::read(file).ok()
}

/// Answers one request with the file of that name in `folder`, or a 404.
fn answer(mut stream: TcpStream, folder: &Path) {
    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => request.extend_from_slice(&buffer[..n]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let target = request
        .lines()
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");
    let name = percent_decode(path.rsplit('/').next().unwrap_or(""));
    let (status, body) = match served(folder, &name) {
        Some(bytes) => ("200 OK", bytes),
        None => ("404 Not Found", Vec::new()),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

/// Serves the files of `folder` on a free local port, and returns the port. The threads end with the process.
fn serve(folder: PathBuf) -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let folder = folder.clone();
            std::thread::spawn(move || answer(stream, &folder));
        }
    });
    Ok(port)
}

fn describe(contract: &Value) -> String {
    let files = contract
        .get("files")
        .and_then(Value::as_array)
        .map_or_else(|| "undefined".to_owned(), |a| a.len().to_string());
    let workflows = contract
        .get("workflows")
        .and_then(Value::as_object)
        .map_or(0, serde_json::Map::len);
    format!("({files} files, {workflows} workflows)")
}

/// Builds, serves and compares. Exit 1 when a file is missing from the zip or a packaged contract differs from the folder one.
pub fn packaged(
    tree: &Path,
    binary: &Path,
    work: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let _ = binary;
    match run(tree, work, out, err) {
        Ok(problems) => i32::from(problems),
        Err(message) => {
            let _ = writeln!(err, "{message}");
            1
        }
    }
}

fn io_error(path: &Path) -> impl Fn(std::io::Error) -> String {
    let path = path.to_owned();
    move |e| format!("{}: {e}", path.display())
}

fn say(out: &mut dyn Write, line: String) -> Result<(), String> {
    writeln!(out, "{line}").map_err(|e| e.to_string())
}

/// Whether a path lies in a `tests` folder at the project root or anywhere below it.
fn in_tests_folder(path: &str) -> bool {
    path.split('/').any(|part| part == "tests")
}

/// (1) The zip lists every file of `pkl/` that the package ships, and no `tests` folder. Prints what it found, and returns whether
/// a file is missing from the zip or a test folder leaked into it.
fn check_zip(tree: &Path, zip: &Path, out: &mut dyn Write) -> Result<bool, String> {
    let mut on_disk: Vec<String> = walk(&tree.join("pkl"), &tree.join("pkl"))
        .into_iter()
        .filter(|p| p != "PklProject" && p != "PklProject.deps.json" && !in_tests_folder(p))
        .collect();
    sort_like_javascript(&mut on_disk);
    let listing = Command::new("unzip")
        .arg("-Z1")
        .arg(zip)
        .output()
        .map_err(|e| format!("unzip: {e}"))?;
    let mut listed: Vec<String> = String::from_utf8_lossy(&listing.stdout)
        .split('\n')
        .filter(|l| !l.is_empty() && !l.ends_with('/'))
        .map(str::to_owned)
        .collect();
    sort_like_javascript(&mut listed);
    let missing: Vec<&str> = on_disk
        .iter()
        .filter(|p| !listed.contains(p))
        .map(String::as_str)
        .collect();
    let extra = listed.iter().filter(|p| !on_disk.contains(p)).count();
    let leaked: Vec<&str> = listed
        .iter()
        .filter(|p| in_tests_folder(p))
        .map(String::as_str)
        .collect();
    say(
        out,
        format!(
            "zip: {} entries, {} files on disk, {} missing from the zip, {extra} extra",
            listed.len(),
            on_disk.len(),
            missing.len()
        ),
    )?;
    if !missing.is_empty() {
        say(out, format!("  missing: {}", missing.join(", ")))?;
    }
    if !leaked.is_empty() {
        say(out, format!("  tests in the zip: {}", leaked.join(", ")))?;
    }
    Ok(!missing.is_empty() || !leaked.is_empty())
}

/// What one option set is rendered with: the package through its URI and the folder, to be compared.
struct Set<'a> {
    name: &'a str,
    body: &'a str,
    base: &'a str,
    port: u16,
}

/// (2) Renders one option set through the package and through the folder, and says whether the contracts are the same. Returns whether
/// there is a problem.
fn compare_set(tree: &Path, work: &Path, set: &Set, out: &mut dyn Write) -> Result<bool, String> {
    let Set {
        name,
        body,
        base,
        port,
    } = set;
    let dir = work.join(name);
    std::fs::create_dir_all(&dir).map_err(io_error(&dir))?;
    let common = format!(
        "ecosystem = \"rust\"\n  toolchain = \"1.96.1\"\n  runnerVersion = \"0.1.9\"\n  {body}"
    );
    let composition = "workflows { ...Builtins.standardWorkflows(options) }\nfiles {\n  ...Builtins.standardFiles(options)\n  ...Builtins.baseFiles(options)\n  ...Builtins.toolingFiles(options)\n  ...Builtins.miseFiles(options)\n  ...Builtins.hkFiles(options)\n}\n";
    let tree_text = tree.display();
    std::fs::write(dir.join("scaffold.pkl"), format!("amends \"{base}#/Config.pkl\"\nimport \"{base}#/Builtins.pkl\"\noptions {{\n  {common}\n}}\n{composition}")).map_err(io_error(&dir))?;
    std::fs::write(dir.join("folder.pkl"), format!("amends \"file://{tree_text}/pkl/Config.pkl\"\nimport \"file://{tree_text}/pkl/Builtins.pkl\"\noptions {{\n  {common}\n}}\n{composition}")).map_err(io_error(&dir))?;
    let packaged = Command::new("pkl")
        .args(["eval", "-f", "json", "--cache-dir"])
        .arg(dir.join("cache"))
        .args([
            "--http-rewrite",
            &format!("https://github.com/=http://localhost:{port}/"),
            "--allowed-resources",
            "package:,https:,http:,prop:",
        ])
        .arg(dir.join("scaffold.pkl"))
        .output()
        .map_err(|e| format!("pkl: {e}"))?;
    if !packaged.status.success() {
        say(
            out,
            format!(
                "{name}: packaged render FAILED\n{}",
                String::from_utf8_lossy(&packaged.stderr)
            ),
        )?;
        return Ok(true);
    }
    let folder = Command::new("pkl")
        .args(["eval", "-f", "json", "--allowed-resources", "file:,prop:"])
        .arg(dir.join("folder.pkl"))
        .output()
        .map_err(|e| format!("pkl: {e}"))?;
    if !folder.status.success() {
        say(
            out,
            format!(
                "{name}: folder render FAILED\n{}",
                String::from_utf8_lossy(&folder.stderr)
            ),
        )?;
        return Ok(true);
    }
    let parse = |bytes: &[u8]| -> Result<Value, String> {
        let mut value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if let Some(object) = value.as_object_mut() {
            object.shift_remove("packageUri");
        }
        Ok(value)
    };
    let (a, b) = (parse(&packaged.stdout)?, parse(&folder.stdout)?);
    let same = serde_json::to_string(&a).ok() == serde_json::to_string(&b).ok();
    say(
        out,
        format!(
            "{name}: packaged contract {} the folder contract {}",
            if same { "equals" } else { "DIFFERS from" },
            describe(&a)
        ),
    )?;
    Ok(!same)
}

fn run(tree: &Path, work: &Path, out: &mut dyn Write, err: &mut dyn Write) -> Result<bool, String> {
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).map_err(io_error(work))?;
    // No publish check (#659): the package is served from `work`, so what github.com holds under this version is not compared.
    let build = Command::new("pkl")
        .args(["project", "package", "--skip-publish-check"])
        .arg(tree.join("pkl"))
        .arg("--output-path")
        .arg(work.join("pkg"))
        .output()
        .map_err(|e| format!("pkl: {e}"))?;
    if !build.status.success() {
        let _ = writeln!(err, "{}", String::from_utf8_lossy(&build.stderr));
        return Ok(true);
    }
    let project_path = tree.join("pkl/PklProject");
    let project = std::fs::read_to_string(&project_path).map_err(io_error(&project_path))?;
    let version = regex::Regex::new(r#"version = "([^"]+)""#)
        .expect("valid")
        .captures(&project)
        .map(|m| m[1].to_owned())
        .ok_or("PklProject has no version line")?;
    let zip = work
        .join("pkg")
        .join(format!("pantheon-scaffold@{version}.zip"));
    let mut problems = check_zip(tree, &zip, out)?;

    let base = format!(
        "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{version}/pantheon-scaffold@{version}"
    );
    let port = serve(work.join("pkg"))?;
    let sets = [
        (
            "skills-binary-composite-all",
            "skillName = \"demo-skill\"\n  crateName = \"demo\"\n  skills = true\n  binary = true\n  compositeAction = true\n  features = \"all\"",
        ),
        ("library", "skills = false\n  binary = false"),
    ];
    for (name, body) in sets {
        problems |= compare_set(
            tree,
            work,
            &Set {
                name,
                body,
                base: &base,
                port,
            },
            out,
        )?;
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percent_escape_is_decoded_and_anything_else_is_left_alone() {
        assert_eq!(
            percent_decode("pantheon-scaffold%400.1.0.zip"),
            "pantheon-scaffold@0.1.0.zip"
        );
        assert_eq!(percent_decode("a%2Fb%20c"), "a/b c");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("%4"), "%4");
        assert_eq!(percent_decode("%41%42"), "AB");
        assert_eq!(percent_decode("x%7e"), "x~");
        assert_eq!(percent_decode("%%41"), "%A");
    }

    #[test]
    fn a_file_is_omitted_when_any_part_of_its_path_is_a_tests_folder() {
        assert!(in_tests_folder("tests/a.feature"));
        assert!(in_tests_folder("Builtins/pages/tests/pages.feature"));
        assert!(!in_tests_folder("Builtins/pages/Builtin.pkl"));
        assert!(!in_tests_folder("Builtins/testsx/Builtin.pkl"));
    }

    #[test]
    fn walk_lists_the_files_of_nested_folders_relative_to_the_base() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
        std::fs::write(dir.path().join("top.txt"), "").unwrap();
        std::fs::write(dir.path().join("a/b/deep.txt"), "").unwrap();
        let mut found = walk(dir.path(), dir.path());
        found.sort();
        assert_eq!(found, ["a/b/deep.txt", "top.txt"]);
        assert!(walk(dir.path(), &dir.path().join("missing")).is_empty());
    }

    fn ask(folder: &Path, chunks: &[&str]) -> String {
        use std::io::Read as _;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let folder = folder.to_owned();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            answer(stream, &folder);
        });
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client.set_nodelay(true).unwrap();
        for chunk in chunks {
            client.write_all(chunk.as_bytes()).unwrap();
            client.flush().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let mut reply = String::new();
        client.read_to_string(&mut reply).unwrap();
        server.join().unwrap();
        reply
    }

    #[test]
    fn the_server_waits_for_the_whole_request_and_answers_with_the_file_or_a_404() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a@b.zip"), "zip-bytes").unwrap();
        let whole = ask(dir.path(), &["GET /dir/a%40b.zip?x=1 HTTP/1.1\r\n\r\n"]);
        assert!(whole.starts_with("HTTP/1.1 200 OK\r\n"), "{whole}");
        assert!(whole.contains("Content-Length: 9\r\n"), "{whole}");
        assert!(whole.ends_with("\r\n\r\nzip-bytes"), "{whole}");
        // The request line arrives in two pieces: the server must read on until the blank line.
        let split = ask(dir.path(), &["GET /a%40", "b.zip HTTP/1.1\r\n", "\r\n"]);
        assert!(split.starts_with("HTTP/1.1 200 OK\r\n"), "{split}");
        let missing = ask(dir.path(), &["GET /nothing.zip HTTP/1.1\r\n\r\n"]);
        assert!(
            missing.starts_with("HTTP/1.1 404 Not Found\r\n"),
            "{missing}"
        );
        assert!(missing.contains("Content-Length: 0\r\n"), "{missing}");
    }

    #[test]
    fn say_writes_the_line_and_reports_a_writer_that_fails() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("disk full"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut out = Vec::new();
        say(&mut out, "hello".to_owned()).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "hello\n");
        assert_eq!(
            say(&mut Broken, "x".to_owned()),
            Err("disk full".to_owned())
        );
    }

    #[test]
    fn a_contract_is_described_by_its_files_and_workflows() {
        assert_eq!(
            describe(&serde_json::json!({ "files": [1, 2], "workflows": { "a": 1 } })),
            "(2 files, 1 workflows)"
        );
        assert_eq!(
            describe(&serde_json::json!({})),
            "(undefined files, 0 workflows)"
        );
    }

    #[test]
    fn the_server_answers_a_file_by_the_last_segment_of_the_path_and_a_404_for_the_rest() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(
            folder.path().join("pantheon-scaffold@1.0.0.zip"),
            b"zip bytes",
        )
        .unwrap();
        let port = serve(folder.path().to_path_buf()).unwrap();
        let get = |path: &str| {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut text = Vec::new();
            stream.read_to_end(&mut text).unwrap();
            String::from_utf8_lossy(&text).into_owned()
        };
        let found = get("/a/b/pantheon-scaffold%401.0.0.zip?x=1");
        assert!(found.starts_with("HTTP/1.1 200 OK\r\n"), "{found}");
        assert!(
            found.contains("Content-Length: 9\r\n") && found.ends_with("zip bytes"),
            "{found}"
        );
        assert!(get("/missing.zip").starts_with("HTTP/1.1 404 Not Found\r\n"));
    }

    /// The status line of the reply to `GET /{target}`, or "no reply" when none comes within two seconds.
    fn status(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        write!(stream, "GET /{target} HTTP/1.1\r\n\r\n").unwrap();
        let mut reply = Vec::new();
        if stream.read_to_end(&mut reply).is_err() {
            return "no reply".to_owned();
        }
        let reply = String::from_utf8_lossy(&reply);
        reply.lines().next().unwrap_or("").to_owned()
    }

    #[test]
    fn the_server_answers_only_a_file_directly_in_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("served");
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("a@b.zip"), "inside").unwrap();
        std::fs::write(folder.join("a..b.zip"), "inside").unwrap();
        std::fs::write(folder.join("sub/inner.txt"), "inside").unwrap();
        let marker = dir.path().join("marker.txt");
        std::fs::write(&marker, "outside").unwrap();
        let port = serve(folder).unwrap();

        for name in ["a%40b.zip", "a..b.zip"] {
            assert_eq!(status(port, name), "HTTP/1.1 200 OK", "{name}");
        }
        let absolute = marker.to_str().unwrap().replace('/', "%2F");
        for name in [
            "..%2Fmarker.txt",
            "%2e%2e%2fmarker.txt",
            &absolute,
            "sub%2Finner.txt",
            "sub",
            "..",
            ".",
            "",
        ] {
            assert_eq!(status(port, name), "HTTP/1.1 404 Not Found", "{name:?}");
        }
    }

    /// Reading a named pipe with no writer blocks, so a server that reads before it checks the file type never replies.
    #[cfg(unix)]
    #[test]
    fn the_server_does_not_read_a_named_pipe() {
        let folder = tempfile::tempdir().unwrap();
        let made = Command::new("mkfifo")
            .arg(folder.path().join("pipe"))
            .status()
            .unwrap();
        assert!(made.success());
        let port = serve(folder.path().to_path_buf()).unwrap();
        assert_eq!(status(port, "pipe"), "HTTP/1.1 404 Not Found");
    }
}
