//! `latest` and `freshness`, and the release and known-bad lists that other commands read too.

use super::{EXIT_ERROR, EXIT_OK, EXIT_REFUSED, Env, Flags, Io};

/// The known-bad list: fetched, or the cached copy, or the snapshot built into the runner.
pub(super) fn load_known_list(flags: &Flags, env: &Env) -> scaffold_core::knownbad::KnownBadResult {
    use scaffold_core::knownbad::{
        KNOWN_BAD_URL, KnownBadOptions, bundled_snapshot, load_known_bad,
    };
    let fetcher = |url: &str| scaffold_core::http::get_text(url, std::time::Duration::from_secs(5));
    let bundled = bundled_snapshot();
    let options = KnownBadOptions {
        url: env.known_bad_url.as_deref().unwrap_or(KNOWN_BAD_URL),
        fetcher: &fetcher,
        bundled: &bundled,
    };
    load_known_bad(&flags.root, &options)
}

/// The newest release that qualifies: stable unless asked otherwise, not a draft, not known bad.
pub(super) fn newest_release(
    flags: &Flags,
    env: &Env,
    include_prereleases: bool,
) -> Result<Option<String>, String> {
    use scaffold_core::latest::{FetchOptions, RELEASES_API, fetch_releases, latest_version};
    use std::time::Duration;
    let fetcher = |url: &str, headers: &[(&str, &str)]| {
        scaffold_core::http::get_text_with(url, Duration::from_secs(15), headers)
    };
    let options = FetchOptions {
        fetcher: &fetcher,
        url: flags.url.as_deref().unwrap_or(RELEASES_API),
        token: env.github_token.as_deref(),
        attempts: flags.attempts,
        delay: Duration::from_secs(2),
    };
    let releases = fetch_releases(&options).map_err(|e| e.to_string())?;
    let known_bad = load_known_list(flags, env).list;
    Ok(latest_version(
        &releases,
        include_prereleases,
        Some(&known_bad),
    ))
}

pub(super) fn run_latest(flags: &Flags, env: &Env, io: &mut Io) -> Result<i32, String> {
    match newest_release(flags, env, flags.include_prereleases)? {
        Some(version) => {
            io.say(&version);
            Ok(EXIT_OK)
        }
        None => {
            let hint = if flags.include_prereleases {
                ""
            } else {
                ". Use --include-prereleases to offer pre-releases"
            };
            io.complain(&format!(
                "no release found that qualifies (stable, not a draft, not known bad){hint}"
            ));
            Ok(EXIT_ERROR)
        }
    }
}

/// The record's address: the flag, then `PANTHEON_SCAFFOLD_FRESHNESS_URL`, then the package repository's own.
fn freshness_url(flags: &Flags, env_value: Option<String>) -> String {
    let from_env = env_value.filter(|value| !value.is_empty());
    flags
        .url
        .clone()
        .or(from_env)
        .unwrap_or_else(|| scaffold_core::freshness::FRESHNESS_URL.to_owned())
}

pub(super) fn run_freshness(flags: &Flags, env: &Env, io: &mut Io) -> Result<i32, String> {
    use scaffold_core::freshness::{CheckOptions, State, check_freshness};
    use std::time::Duration;
    let url = freshness_url(flags, env.freshness_url.clone());
    let fetcher = |url: &str| scaffold_core::http::get_text(url, Duration::from_secs(15));
    let options = CheckOptions {
        fetcher: &fetcher,
        url: &url,
        now: time::OffsetDateTime::now_utc(),
        max_age_days: flags.max_age_days,
        attempts: flags.attempts,
        delay: Duration::from_secs(2),
        sleep: &std::thread::sleep,
    };
    let result = check_freshness(&options).map_err(|e| e.to_string())?;
    let when = format!("{} day(s) ago ({})", result.age_days, result.checked_at);
    if result.state == State::Stale {
        io.complain(&format!(
            "stale: the last successful pin check was {when}, more than {}. The pin-update workflow has stopped running or failing.",
            flags.max_age_days
        ));
        return Ok(EXIT_REFUSED);
    }
    io.say(&format!("fresh: the last successful pin check was {when}"));
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{KNOWN_BAD_PATH, flags, go, go_env, here, stub};

    /// Serves one canned answer per connection, in order, and returns the address.
    fn serve(answers: Vec<(u16, String)>) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for (status, body) in answers {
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
                let text = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(text.as_bytes());
            }
        });
        format!("http://{address}/freshness.json")
    }

    /// A freshness record for a check made `days` days ago (negative: ahead).
    fn record_from(days: i64) -> String {
        let when = time::OffsetDateTime::now_utc() - time::Duration::days(days);
        let text = when
            .format(&time::macros::format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
            ))
            .unwrap();
        format!("{{\"schemaVersion\":1,\"lastSuccessfulPinCheck\":\"{text}\"}}")
    }

    fn freshness_against(answer: (u16, String), extra: &[&str]) -> (i32, String, String) {
        let url = serve(vec![answer]);
        let mut items = vec!["freshness", "--url", url.as_str()];
        items.extend_from_slice(extra);
        go(&items, &here())
    }

    #[test]
    fn a_recent_record_is_fresh() {
        let (code, out, err) = freshness_against((200, record_from(3)), &[]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(
            out.starts_with("fresh: the last successful pin check was 3 day(s) ago ("),
            "{out}"
        );
        assert!(out.ends_with("Z)\n"), "{out}");
    }

    #[test]
    fn a_record_older_than_thirty_days_is_stale() {
        let (code, out, err) = freshness_against((200, record_from(40)), &[]);
        assert_eq!((code, out.as_str()), (EXIT_REFUSED, ""));
        assert!(
            err.starts_with("stale: the last successful pin check was 40 day(s) ago ("),
            "{err}"
        );
        assert!(
            err.ends_with(
                "Z), more than 30. The pin-update workflow has stopped running or failing.\n"
            ),
            "{err}"
        );
    }

    #[test]
    fn the_age_limit_can_be_changed() {
        let (code, _, err) = freshness_against((200, record_from(10)), &["--max-age-days", "5"]);
        assert_eq!(code, EXIT_REFUSED);
        assert!(err.contains("more than 5."), "{err}");
        assert_eq!(
            freshness_against((200, record_from(10)), &["--max-age-days", "11"]).0,
            EXIT_OK
        );
    }

    #[test]
    fn a_record_that_cannot_be_used_is_an_error_with_its_reason() {
        let cases = [
            (200, "not json".to_owned(), "is not valid JSON"),
            (
                200,
                "{\"schemaVersion\":2,\"lastSuccessfulPinCheck\":\"2026-11-08T12:00:00Z\"}"
                    .to_owned(),
                "this runner reads 1",
            ),
            (
                200,
                "{\"schemaVersion\":1,\"lastSuccessfulPinCheck\":\"2026-11-08T12:00:00+01:00\"}"
                    .to_owned(),
                "must be a UTC time",
            ),
            (200, record_from(-3), "dated in the future"),
            (500, "boom".to_owned(), "failing closed: HTTP 500"),
        ];
        for (status, body, expected) in cases {
            let (code, out, err) = freshness_against((status, body), &["--attempts", "1"]);
            assert_eq!((code, out.as_str()), (EXIT_ERROR, ""), "{expected}");
            assert!(err.contains(expected), "{expected}: {err}");
        }
    }

    #[test]
    fn freshness_reads_the_address_from_the_given_environment() {
        let server = stub(vec![("/freshness.json", 200, record_from(2))]);
        let env = Env {
            freshness_url: Some(format!("{}/freshness.json", server.base)),
            ..Env::default()
        };
        let (code, out, _) = go_env(&["freshness"], &env, &here());
        assert_eq!(code, EXIT_OK);
        assert!(
            out.starts_with("fresh: the last successful pin check was 2 day(s) ago"),
            "{out}"
        );
    }

    #[test]
    fn the_url_comes_from_the_flag_then_the_environment_then_the_default() {
        use scaffold_core::freshness::FRESHNESS_URL;
        let with_flag = flags(&["freshness", "--url", "http://flag"]);
        assert_eq!(
            freshness_url(&with_flag, Some("http://env".into())),
            "http://flag"
        );
        assert_eq!(
            freshness_url(&flags(&["freshness"]), Some("http://env".into())),
            "http://env"
        );
        assert_eq!(freshness_url(&flags(&["freshness"]), None), FRESHNESS_URL);
        assert_eq!(
            freshness_url(&flags(&["freshness"]), Some(String::new())),
            FRESHNESS_URL,
            "an empty variable is not an address"
        );
    }

    /// `latest` against a stub that serves `releases` and, optionally, a known-bad list.
    fn latest_against(
        releases: &str,
        known_bad: Option<&str>,
        extra: &[&str],
    ) -> (i32, String, String) {
        let mut routes = vec![("/releases", 200, releases.to_owned())];
        if let Some(list) = known_bad {
            routes.push((KNOWN_BAD_PATH, 200, list.to_owned()));
        }
        let server = stub(routes);
        let repo = tempfile::tempdir().unwrap();
        let env = Env {
            known_bad_url: Some(format!("{}{KNOWN_BAD_PATH}", server.base)),
            ..Env::default()
        };
        let (url, root) = (
            format!("{}/releases", server.base),
            repo.path().display().to_string(),
        );
        let mut items = vec!["latest", "--url", url.as_str(), "--root", root.as_str()];
        items.extend_from_slice(extra);
        go_env(&items, &env, &here())
    }

    const RELEASES: &str = r#"[{"tag_name":"v0.1.4"},{"tag_name":"v0.1.5"},{"tag_name":"v0.2.0","prerelease":true},{"tag_name":"v0.3.0","draft":true}]"#;

    #[test]
    fn latest_names_the_newest_stable_release() {
        assert_eq!(
            latest_against(RELEASES, None, &[]),
            (EXIT_OK, "0.1.5\n".to_owned(), String::new())
        );
    }

    #[test]
    fn latest_offers_a_pre_release_only_when_asked() {
        let (code, out, _) = latest_against(RELEASES, None, &["--include-prereleases"]);
        assert_eq!((code, out.as_str()), (EXIT_OK, "0.2.0\n"));
    }

    #[test]
    fn latest_skips_a_version_on_the_known_bad_list() {
        let list = r#"{"versions":[{"version":"0.1.5","reason":"broken"}]}"#;
        let (code, out, err) = latest_against(RELEASES, Some(list), &[]);
        assert_eq!((code, out.as_str(), err.as_str()), (EXIT_OK, "0.1.4\n", ""));
    }

    #[test]
    fn latest_ignores_a_tag_that_is_not_a_version() {
        let (code, out, _) = latest_against(
            r#"[{"tag_name":"nightly"},{"tag_name":"v0.1.5"}]"#,
            None,
            &[],
        );
        assert_eq!((code, out.as_str()), (EXIT_OK, "0.1.5\n"));
    }

    #[test]
    fn latest_with_nothing_that_qualifies_is_an_error_with_a_hint() {
        let only_pre = r#"[{"tag_name":"v0.2.0","prerelease":true}]"#;
        let (code, out, err) = latest_against(only_pre, None, &[]);
        assert_eq!((code, out.as_str()), (EXIT_ERROR, ""));
        assert_eq!(
            err,
            "no release found that qualifies (stable, not a draft, not known bad). Use --include-prereleases to offer pre-releases\n"
        );
        let (code, _, err) = latest_against("[]", None, &["--include-prereleases"]);
        assert_eq!(code, EXIT_ERROR);
        assert_eq!(
            err,
            "no release found that qualifies (stable, not a draft, not known bad)\n"
        );
    }

    #[test]
    fn latest_fails_closed_when_the_release_list_cannot_be_fetched() {
        let server = stub(vec![("/releases", 500, "boom".to_owned())]);
        let (url, repo) = (
            format!("{}/releases", server.base),
            tempfile::tempdir().unwrap(),
        );
        let root = repo.path().display().to_string();
        let (code, out, err) = go_env(
            &["latest", "--url", &url, "--root", &root, "--attempts", "1"],
            &Env::default(),
            &here(),
        );
        assert_eq!((code, out.as_str()), (EXIT_ERROR, ""));
        assert!(
            err.contains("after 1 attempts, failing closed: HTTP 500"),
            "{err}"
        );
    }

    #[test]
    fn latest_fails_when_the_answer_is_not_a_list_of_releases() {
        let (code, _, err) = latest_against(r#"{"message":"rate limited"}"#, None, &[]);
        assert_eq!(code, EXIT_ERROR);
        assert!(
            err.ends_with("/releases did not return a list of releases\n"),
            "{err}"
        );
    }

    #[test]
    fn latest_sends_the_github_token_and_the_accept_header_when_there_is_a_token() {
        let server = stub(vec![("/releases", 200, "[]".to_owned())]);
        let repo = tempfile::tempdir().unwrap();
        let env = Env {
            github_token: Some("t0ken".to_owned()),
            known_bad_url: Some(format!("{}{KNOWN_BAD_PATH}", server.base)),
            ..Env::default()
        };
        let (url, root) = (
            format!("{}/releases", server.base),
            repo.path().display().to_string(),
        );
        let items = [
            "latest",
            "--url",
            url.as_str(),
            "--root",
            root.as_str(),
            "--attempts",
            "1",
        ];
        go_env(&items, &env, &here());
        let sent = server.requests_for("/releases");
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(
            sent[0].contains("accept: application/vnd.github+json\r\n"),
            "{}",
            sent[0]
        );
        assert!(
            sent[0].contains("authorization: bearer t0ken\r\n"),
            "{}",
            sent[0]
        );
        let known_bad = server.requests_for(KNOWN_BAD_PATH);
        assert!(
            !known_bad.is_empty() && known_bad.iter().all(|r| !r.contains("authorization")),
            "the token goes to GitHub's API only"
        );
        let without = Env {
            github_token: None,
            ..env
        };
        go_env(&items, &without, &here());
        let sent = server.requests_for("/releases");
        assert_eq!(sent.len(), 2);
        assert!(!sent[1].contains("authorization"), "{}", sent[1]);
    }

    #[test]
    fn an_empty_token_sends_no_authorization_header() {
        let server = stub(vec![("/releases", 200, "[]".to_owned())]);
        let repo = tempfile::tempdir().unwrap();
        let env = Env {
            github_token: Some(String::new()),
            known_bad_url: Some(format!("{}{KNOWN_BAD_PATH}", server.base)),
            ..Env::default()
        };
        let (url, root) = (
            format!("{}/releases", server.base),
            repo.path().display().to_string(),
        );
        go_env(
            &["latest", "--url", &url, "--root", &root, "--attempts", "1"],
            &env,
            &here(),
        );
        assert!(!server.requests_for("/releases")[0].contains("authorization"));
    }
}
