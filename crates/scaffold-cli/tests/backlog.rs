//! `backlog migrate-status` through the real binary, with a fake `gh` on the PATH: its exit code reaches the shell. What it moves is
//! tested beside the code, in `scaffold-core`.

use std::process::Command;

mod common;
use common::program;

/// A repository with no open issue and one planned status, or a `gh` that is not signed in.
const FAKE_GH: &str = r#"#!/bin/sh
if [ -n "$GH_FAILS" ]; then echo "not signed in" >&2; exit 4; fi
case "$1" in
  repo) echo octo/demo ;;
  *) echo '{"data":{"repository":{
       "issues":{"nodes":[],"pageInfo":{"hasNextPage":false,"endCursor":null}},
       "refs":{"nodes":[],"pageInfo":{"hasNextPage":false,"endCursor":null}},
       "planningStatuses":{"nodes":[{"id":"IS_T","name":"Todo","category":{"key":"planned"}}]}}}}' ;;
esac
"#;

fn migrate_status(env: &[(&str, &str)]) -> (i32, String, String) {
    let dir = tempfile::tempdir().unwrap();
    program(&dir.path().join("gh"), FAKE_GH);
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"))
        .args(["backlog", "migrate-status", "--from", "Readiness"])
        .current_dir(dir.path())
        .env("PATH", path)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn migrate_status_reports_what_it_did_and_fails_when_gh_does() {
    let (code, out, err) = migrate_status(&[]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.starts_with("nothing to move"), "{out}");
    let (code, out, err) = migrate_status(&[("GH_FAILS", "1")]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("gh repo view"), "{err}");
}
