//! A local web server standing in for GitHub, so a package built here can be loaded from its package URI.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

/// A server that answers every request with the file of that name (the last segment of the path, percent-decoded) in a folder, or a 404.
/// It runs for as long as the process does.
#[derive(Debug)]
pub struct Server {
    pub port: u16,
}

/// A server that answers every request with the file of that name in `folder`, or a 404.
///
/// # Panics
///
/// Panics when the server cannot bind a loopback port or read its address.
pub fn serve_folder(folder: &Path) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("an address").port();
    let folder = folder.to_owned();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let folder = folder.clone();
            std::thread::spawn(move || answer(stream, &folder));
        }
    });
    Server { port }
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

/// A server that answers a request for a path with the status and body listed for it, and a 500 for any other path. It stands in for the GitHub API
/// for the tests of the pin update. It runs for as long as the process does.
///
/// # Panics
///
/// Panics when the server cannot bind a loopback port or read its address.
pub fn serve_routes(routes: std::collections::BTreeMap<String, (u16, String)>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("an address").port();
    let routes = std::sync::Arc::new(routes);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let routes = std::sync::Arc::clone(&routes);
            std::thread::spawn(move || answer_route(stream, &routes));
        }
    });
    Server { port }
}

fn answer_route(mut stream: TcpStream, routes: &std::collections::BTreeMap<String, (u16, String)>) {
    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => request.extend_from_slice(&buffer[..n]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let path = request
        .lines()
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .unwrap_or("/");
    let (status, body) = routes
        .get(path)
        .cloned()
        .unwrap_or((500, format!("no route for {path}")));
    let text = format!(
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(text.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let port = serve_folder(&folder).port;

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
        let made = std::process::Command::new("mkfifo")
            .arg(folder.path().join("pipe"))
            .status()
            .unwrap();
        assert!(made.success());
        let port = serve_folder(folder.path()).port;
        assert_eq!(status(port, "pipe"), "HTTP/1.1 404 Not Found");
    }
}
