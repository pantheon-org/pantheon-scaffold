//! A plain HTTPS GET that returns the body as text, over `ureq`. The runner's network commands (`freshness`, `latest`,
//! `upgrade`) use it and add their own retries on top.

use std::time::Duration;

/// Why a fetch gave no text.
#[derive(Debug)]
#[non_exhaustive]
pub enum HttpError {
    /// The server answered with a status outside 200 to 299.
    Status(u16),
    /// There is no answer: a bad URL, no connection, a timeout or a redirect problem.
    Request(ureq::Error),
    /// The body of a successful answer could not be read.
    Body(ureq::Error),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Status(status) => write!(f, "HTTP {status}"),
            Self::Request(cause) | Self::Body(cause) => cause.fmt(f),
        }
    }
}

impl std::error::Error for HttpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Status(_) => None,
            Self::Request(cause) | Self::Body(cause) => Some(cause),
        }
    }
}

/// Fetches `url` and returns the body. Redirects are followed. A status outside 200 to 299 is the error `HTTP <status>`;
/// anything else that goes wrong is the error text of the connection. The whole request, body included, is stopped
/// after `timeout`.
///
/// # Errors
/// Returns an error when the request fails (invalid URL, connection error, timeout or redirect problem), or the status is outside 200 to 299 as `HTTP <status>`.
pub fn get_text(url: &str, timeout: Duration) -> Result<String, HttpError> {
    get_text_with(url, timeout, &[])
}

/// Like `get_text`, with request headers.
///
/// # Errors
/// Returns an error for the same reasons as [`get_text`].
pub fn get_text_with(
    url: &str,
    timeout: Duration,
    headers: &[(&str, &str)],
) -> Result<String, HttpError> {
    let response = get_with_status(url, timeout, headers)?;
    if !(200..300).contains(&response.status) {
        return Err(HttpError::Status(response.status));
    }
    Ok(response.body)
}

/// The answer to a request, whatever its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// The body as text. Empty when the status is outside 200 to 299 and the body could not be read.
    pub body: String,
}

/// Like `get_text_with`, but a status outside 200 to 299 is an answer and not an error, so a caller can tell a 404 from a 503.
/// Anything that goes wrong before there is an answer (no connection, a timeout, a body that cannot be read after a success) is
/// the error text of the connection.
///
/// # Errors
/// Returns an error when the request cannot be sent (invalid URL, connection error or timeout), or the body of a 2xx response cannot be read.
pub fn get_with_status(
    url: &str,
    timeout: Duration,
    headers: &[(&str, &str)],
) -> Result<Response, HttpError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        // A status is an answer here, and `get_text_with` turns it into `HTTP <status>`, the way the TypeScript runner reports it.
        .http_status_as_error(false)
        .build()
        .into();
    let mut request = agent.get(url);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut response = request.call().map_err(HttpError::Request)?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string();
    let body = if (200..300).contains(&status) {
        body.map_err(HttpError::Body)?
    } else {
        body.unwrap_or_default()
    };
    Ok(Response { status, body })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Serves each canned response once, in order, on a local port, and returns the address. The server answers each
    /// connection and closes it. `None` as a response means "read the request and never answer".
    fn serve(responses: Vec<Option<(u16, &'static str, &'static str)>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut seen = Vec::new();
                let mut buffer = [0u8; 1024];
                while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => seen.extend_from_slice(&buffer[..n]),
                    }
                }
                match response {
                    Some((status, extra, body)) => {
                        let text = format!(
                            "HTTP/1.1 {status} X\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(text.as_bytes());
                    }
                    None => std::thread::sleep(Duration::from_secs(5)),
                }
            }
        });
        format!("http://{address}")
    }

    #[test]
    fn a_200_returns_the_body_as_text() {
        let base = serve(vec![Some((200, "", "hello é"))]);
        assert_eq!(
            get_text(&format!("{base}/x"), Duration::from_secs(5)).unwrap(),
            "hello é"
        );
    }

    #[test]
    fn every_status_outside_200_to_299_is_an_error_naming_it() {
        for status in [301u16, 404, 429, 500, 503] {
            let extra = if status == 301 {
                "Location: /missing-target\r\n"
            } else {
                ""
            };
            let base = serve(vec![Some((status, extra, "no"))]);
            let result = get_text(&format!("{base}/x"), Duration::from_secs(5));
            // A 301 without a usable target is reported as an HTTP error too, not followed forever.
            assert!(result.is_err(), "{status}: {result:?}");
            if status != 301 {
                let error = result.unwrap_err();
                assert!(
                    matches!(error, HttpError::Status(s) if s == status),
                    "{error:?}"
                );
                assert_eq!(error.to_string(), format!("HTTP {status}"));
            }
        }
    }

    #[test]
    fn the_headers_are_sent() {
        use std::sync::mpsc;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (sent, seen) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0u8; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut buffer).unwrap();
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..n]);
            }
            sent.send(String::from_utf8_lossy(&request).to_lowercase())
                .unwrap();
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        });
        let headers = [
            ("Accept", "application/vnd.github+json"),
            ("Authorization", "Bearer t0ken"),
        ];
        assert_eq!(
            get_text_with(
                &format!("http://{address}/x"),
                Duration::from_secs(5),
                &headers
            )
            .unwrap(),
            "ok"
        );
        let request = seen.recv().unwrap();
        assert!(
            request.contains("accept: application/vnd.github+json\r\n"),
            "{request}"
        );
        assert!(
            request.contains("authorization: bearer t0ken\r\n"),
            "{request}"
        );
    }

    #[test]
    fn a_204_and_a_299_style_success_are_accepted() {
        let base = serve(vec![Some((204, "", ""))]);
        assert_eq!(
            get_text(&format!("{base}/x"), Duration::from_secs(5)).unwrap(),
            ""
        );
    }

    #[test]
    fn a_status_outside_200_to_299_is_an_answer_with_its_body_for_a_caller_that_wants_to_tell_them_apart()
     {
        for status in [404u16, 429, 500, 503] {
            let base = serve(vec![Some((status, "", "{\"message\":\"no\"}"))]);
            assert_eq!(
                get_with_status(&format!("{base}/x"), Duration::from_secs(5), &[]).unwrap(),
                Response {
                    status,
                    body: "{\"message\":\"no\"}".to_owned()
                },
                "{status}"
            );
        }
    }

    #[test]
    fn a_200_is_an_answer_with_its_body() {
        let base = serve(vec![Some((200, "", "hello"))]);
        assert_eq!(
            get_with_status(&format!("{base}/x"), Duration::from_secs(5), &[]).unwrap(),
            Response {
                status: 200,
                body: "hello".to_owned()
            }
        );
    }

    #[test]
    fn no_answer_at_all_is_still_an_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let error = get_with_status(
            &format!("http://127.0.0.1:{port}/x"),
            Duration::from_secs(5),
            &[],
        )
        .unwrap_err();
        assert!(matches!(error, HttpError::Request(_)), "{error:?}");
        assert!(std::error::Error::source(&error).is_some(), "{error:?}");
    }

    #[test]
    fn a_redirect_is_followed() {
        let base = serve(vec![
            Some((302, "Location: /final\r\n", "")),
            Some((200, "", "arrived")),
        ]);
        assert_eq!(
            get_text(&format!("{base}/start"), Duration::from_secs(5)).unwrap(),
            "arrived"
        );
    }

    #[test]
    fn a_connection_that_is_refused_is_an_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert!(
            get_text(
                &format!("http://127.0.0.1:{port}/x"),
                Duration::from_secs(5)
            )
            .is_err()
        );
    }

    #[test]
    fn a_server_that_never_answers_is_stopped_at_the_timeout() {
        let base = serve(vec![None]);
        let started = std::time::Instant::now();
        let result = get_text(&format!("{base}/x"), Duration::from_millis(400));
        assert!(result.is_err());
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_url_that_is_not_a_url_is_an_error() {
        assert!(get_text("not a url", Duration::from_secs(1)).is_err());
    }
}
