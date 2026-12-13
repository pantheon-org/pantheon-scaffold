//! Feeds adversarial inputs to the pure parsers and asserts that each one returns — `Ok` or `Err`, never a panic, a hang
//! or an abort. `yaml_corpus.rs` is the model for the table; this suite differs in what it asserts: not a value, but that
//! the parse survives, because a repository file, a checksums download or a release list must never be able to stop the
//! runner (the contract is a drift entry, a refusal or an exit code; `docs/migrate.md` says no YAML file can stop a run).
//!
//! The cases are the shapes that have broken a YAML, JSON, semver or path parser elsewhere, plus the ones this repository
//! has actually been bitten by: the nesting document of #277 is here as the regression test for its depth limit.
//!
//! The corpus runs in one child copy of this binary. A stack overflow aborts the process, so a case that aborts in the
//! parent would take the whole test binary down and the cases after it would never run; in the child it is one failed
//! case, and the parent reads the last case the child started from its output and names it.
//!
//! Every input is text, or a pair of arguments, or a release list. The CLI hands text to these parsers after
//! `String::from_utf8_lossy`, so invalid UTF-8 is a case at that boundary rather than inside a parser that takes `&str`.

use std::path::Path;

use scaffold_core::contract::Pin;
use scaffold_core::{
    checksums, equality, freshness, knownbad, latest, manifest, paths, pins, semver, versions,
};

/// The checksum file asked for by name, so `find_checksum` is given a name that a valid file would hold.
const ASSET: &str = "pantheon-scaffold-linux-x64.tar.gz";

/// One case: the parser, the shape it is given, and that input.
struct Case {
    parser: &'static str,
    name: &'static str,
    input: Input,
}

enum Input {
    Text(String),
    /// Two arguments, for `compare_semver`.
    Pair(String, String),
    /// The release list of `latest_version`.
    Releases(Vec<latest::Release>),
}

/// The text of a case that has one.
fn text(case: &Case) -> &str {
    match &case.input {
        Input::Text(text) => text,
        Input::Pair(..) | Input::Releases(_) => {
            panic!("{}: {} takes no single text", case.parser, case.name)
        }
    }
}

impl Case {
    /// The first 80 bytes of the input, escaped, for a failure message.
    fn preview(&self) -> String {
        let shown = match &self.input {
            Input::Text(text) => text.clone(),
            Input::Pair(a, b) => format!("{a} vs {b}"),
            Input::Releases(releases) => releases
                .iter()
                .map(|r| r.tag_name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        };
        let mut end = shown.len().min(80);
        while !shown.is_char_boundary(end) {
            end -= 1;
        }
        serde_json::to_string(&shown[..end]).expect("a string serialises")
    }
}

fn text_case(parser: &'static str, name: &'static str, input: impl Into<String>) -> Case {
    Case {
        parser,
        name,
        input: Input::Text(input.into()),
    }
}

#[test]
fn every_hostile_input_returns_a_verdict() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "child_runs_the_hostile_corpus",
            "--exact",
            "--include-ignored",
            "--nocapture",
        ])
        .output()
        .expect("the corpus runs in a child process");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stdout
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("start "))
        .unwrap_or("(no case started)");
    assert!(
        output.status.success(),
        "the corpus did not return; the last case it started was {last}\n{stdout}{stderr}"
    );
    let done = format!("done {}", cases().len());
    assert!(
        stdout.contains(&done),
        "the child did not run every case ({done})\n{stdout}{stderr}"
    );
}

#[test]
#[ignore = "run only by the test above, in a child process"]
fn child_runs_the_hostile_corpus() {
    let all = cases();
    let mut failed = Vec::new();
    for case in &all {
        // Flushed by the line feed, so the parent has it even if the next call aborts.
        println!("start {}: {}", case.parser, case.name);
        if std::panic::catch_unwind(|| run(case)).is_err() {
            failed.push(format!(
                "{}: {} panicked, input starts {}",
                case.parser,
                case.name,
                case.preview()
            ));
        }
    }
    println!("done {}", all.len());
    assert!(
        failed.is_empty(),
        "cases that did not return cleanly:\n  {}",
        failed.join("\n  ")
    );
}

/// Calls the parser once and keeps nothing: the assertion is that it returned.
fn run(case: &Case) {
    match case.parser {
        "equality::parse_yaml" => {
            let _ = equality::parse_yaml(text(case));
        }
        "equality::find_duplicate_keys" => {
            let _ = equality::find_duplicate_keys(text(case));
        }
        "equality::compare_workflows" => {
            let _ = equality::compare_workflows(text(case), text(case));
        }
        "equality::directive_comments" => {
            let _ = equality::directive_comments(text(case));
        }
        "manifest::parse_manifest" => {
            let _ = manifest::parse_manifest(text(case));
        }
        "checksums::parse_checksums" => {
            let _ = checksums::parse_checksums(text(case));
        }
        "checksums::find_checksum" => {
            let _ = checksums::find_checksum(text(case), ASSET);
        }
        "knownbad::parse_known_bad" => {
            let _ = knownbad::parse_known_bad(text(case));
        }
        "freshness::parse_freshness" => {
            let _ = freshness::parse_freshness(text(case));
        }
        "semver::parse_semver" => {
            let _ = semver::parse_semver(text(case));
        }
        "semver::compare_semver" => {
            let Input::Pair(a, b) = &case.input else {
                panic!("{}: {} is not a pair", case.parser, case.name);
            };
            let _ = semver::compare_semver(a, b);
        }
        "versions::scan" => {
            let _ = versions::scan(text(case));
        }
        "versions::append_versions" => {
            let known = [Pin {
                action: "actions/checkout".to_owned(),
                sha: "a".repeat(40),
                version: "v4".to_owned(),
            }];
            let _ = versions::append_versions(text(case), &known);
        }
        "pins::moved_imports" => {
            let checksum = "a".repeat(64);
            let next = pins::NewPins {
                version: "0.5.1",
                checksum: &checksum,
            };
            let _ = pins::moved_imports(text(case), &next);
        }
        "paths::resolve_inside" => {
            let _ = paths::resolve_inside(Path::new("/"), text(case));
        }
        "latest::latest_version" => {
            let Input::Releases(releases) = &case.input else {
                panic!("{}: {} is not a release list", case.parser, case.name);
            };
            let _ = latest::latest_version(releases, false, None);
        }
        other => panic!("no runner for {other}"),
    }
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    workflow_text(&mut out);
    json_documents(&mut out);
    versions_text(&mut out);
    semver_text(&mut out);
    paths_text(&mut out);
    release_lists(&mut out);
    out
}

/// The four parsers that read a file's text, so one document reaches every one of them. #277's document has to survive
/// all four, not only the parse.
const WORKFLOW_PARSERS: [&str; 4] = [
    "equality::parse_yaml",
    "equality::find_duplicate_keys",
    "equality::compare_workflows",
    "equality::directive_comments",
];

fn workflow_text(out: &mut Vec<Case>) {
    let long = "x".repeat(256 * 1024);
    let docs: Vec<(&'static str, String)> = vec![
        // Nesting.
        ("nesting-past-the-limit", format!("{}x\n", "- ".repeat(8_000))),
        ("nesting-at-the-limit", format!("{}x\n", "- ".repeat(128))),
        (
            "nesting-flow-sequence",
            format!("{}x{}", "[".repeat(8_000), "]".repeat(8_000)),
        ),
        (
            "nesting-flow-mapping",
            format!("{}1{}", "{a: ".repeat(8_000), "}".repeat(8_000)),
        ),
        // Size.
        ("one-very-long-line", format!("a: {long}\n")),
        ("one-very-long-scalar", format!("a: '{long}'\n")),
        (
            "ten-thousand-keys",
            (0..10_000).map(|i| format!("k{i}: {i}\n")).collect(),
        ),
        // YAML syntax.
        ("duplicate-keys", "a: 1\na: 2\n".to_owned()),
        (
            "merge-key-with-a-sequence",
            "a: &a\n  k: 1\nb: &b\n  j: 2\nd:\n  <<: [*a, *b]\n".to_owned(),
        ),
        ("merge-key-with-a-scalar", "d:\n  <<: 1\n".to_owned()),
        ("anchor-and-alias", "a: &x 1\nb: *x\n".to_owned()),
        ("alias-that-names-nothing", "b: *nope\n".to_owned()),
        ("tags", "a: !t 1\nb: !!str 1\n".to_owned()),
        ("directive", "%YAML 1.2\n---\na: 1\n".to_owned()),
        ("several-documents", "a: 1\n---\nb: 2\n".to_owned()),
        ("only-document-markers", "---\n...\n".to_owned()),
        (
            "keys-that-are-collections",
            "? [a, b]\n: c\n? {x: 1}\n: d\n".to_owned(),
        ),
        (
            "block-scalars",
            "a: |\n  x\nb: >-\n  y\nc: |2-\n    z\nd: >+3\n   w\n".to_owned(),
        ),
        ("tab-in-indentation", "a:\n\tb: 1\n".to_owned()),
        ("unclosed-quote", "a: \"x\n".to_owned()),
        ("unclosed-bracket", "a: [1\n".to_owned()),
        ("empty", String::new()),
        ("lone-dash", "-\n".to_owned()),
        // Lines.
        ("crlf", "a: 1\r\nb: 2\r\n".to_owned()),
        ("carriage-return-only", "a: 1\rb: 2\r".to_owned()),
        ("byte-order-mark", "\u{feff}a: 1\n".to_owned()),
        ("u2028-and-u2029", "a: 1\u{2028}b: 2\u{2029}".to_owned()),
        ("nul-escape", "a: \"\\0\"\n".to_owned()),
        ("no-trailing-newline", "a: 1".to_owned()),
        (
            "invalid-utf-8-at-the-cli-boundary",
            String::from_utf8_lossy(b"a: \xff\xfe\n").into_owned(),
        ),
        // Numbers.
        (
            "numbers-at-their-edges",
            "a: 9007199254740992\nb: 9007199254740993\nc: 18446744073709551615\nd: -0\ne: 1e400\nf: .nan\ng: .inf\nh: 007\ni: 0x1f\nj: 0o17\nk: 1_000\n".to_owned(),
        ),
    ];
    for parser in WORKFLOW_PARSERS {
        for (name, input) in &docs {
            out.push(text_case(parser, name, input.clone()));
        }
    }
}

fn json_documents(out: &mut Vec<Case>) {
    let sha = "a".repeat(64);
    let deep_json = format!("{}{}", "{".repeat(2_000), "}".repeat(2_000));

    let manifests: Vec<(&'static str, String)> = vec![
        ("not-json", "not json".to_owned()),
        ("empty", String::new()),
        ("top-level-array", "[]".to_owned()),
        ("missing-manifest-version", "{}".to_owned()),
        (
            "manifest-version-as-a-string",
            r#"{"manifestVersion":"1"}"#.to_owned(),
        ),
        ("deeply-nested-json", deep_json.clone()),
        (
            "duplicate-keys",
            r#"{"manifestVersion":1,"manifestVersion":1}"#.to_owned(),
        ),
        ("byte-order-mark", "\u{feff}{}".to_owned()),
        (
            "number-past-the-range",
            r#"{"manifestVersion":1e400}"#.to_owned(),
        ),
    ];
    for (name, input) in manifests {
        out.push(text_case("manifest::parse_manifest", name, input));
    }

    let known_bad: Vec<(&'static str, String)> = vec![
        (
            "version-that-is-not-a-version",
            r#"{"versions":[{"version":"nightly","reason":"x"}]}"#.to_owned(),
        ),
        (
            "entry-without-a-reason",
            r#"{"versions":[{"version":"0.5.0"}]}"#.to_owned(),
        ),
        (
            "entry-that-is-not-an-object",
            r#"{"versions":["0.5.0"]}"#.to_owned(),
        ),
        ("top-level-array", "[]".to_owned()),
        ("empty", String::new()),
        ("deeply-nested-json", deep_json.clone()),
    ];
    for (name, input) in known_bad {
        out.push(text_case("knownbad::parse_known_bad", name, input));
    }

    let freshness: Vec<(&'static str, String)> = vec![
        ("not-json", "nope".to_owned()),
        ("top-level-array", "[]".to_owned()),
        ("wrong-schema-version", r#"{"schemaVersion":2}"#.to_owned()),
        (
            "time-with-an-offset",
            r#"{"schemaVersion":1,"lastSuccessfulPinCheck":"2026-11-08T12:00:00+01:00"}"#
                .to_owned(),
        ),
        (
            "the-thirtieth-of-february",
            r#"{"schemaVersion":1,"lastSuccessfulPinCheck":"2026-02-30T12:00:00Z"}"#.to_owned(),
        ),
        (
            "leap-second",
            r#"{"schemaVersion":1,"lastSuccessfulPinCheck":"2026-12-31T23:59:60Z"}"#.to_owned(),
        ),
        (
            "five-digit-year",
            r#"{"schemaVersion":1,"lastSuccessfulPinCheck":"99999-01-01T00:00:00Z"}"#.to_owned(),
        ),
        ("deeply-nested-json", deep_json.clone()),
    ];
    for (name, input) in freshness {
        out.push(text_case("freshness::parse_freshness", name, input));
    }

    let checksum_lines: Vec<(&'static str, String)> = vec![
        ("one-line", format!("{sha}  {ASSET}\n")),
        ("repeated-name", format!("{sha}  {ASSET}\n{sha}  {ASSET}\n")),
        ("name-with-a-space", format!("{sha}  a b\n")),
        (
            "digest-of-63-characters",
            format!("{}  {ASSET}\n", "a".repeat(63)),
        ),
        (
            "digest-in-upper-case",
            format!("{}  {ASSET}\n", "A".repeat(64)),
        ),
        ("crlf", format!("{sha}  {ASSET}\r\n")),
        ("no-final-newline", format!("{sha}  {ASSET}")),
        ("nul-in-the-name", format!("{sha}  \0\n")),
        (
            "very-long-line",
            format!("{sha}  {}\n", "n".repeat(1_000_000)),
        ),
        ("empty", String::new()),
    ];
    for (name, input) in checksum_lines {
        out.push(text_case("checksums::parse_checksums", name, input.clone()));
        out.push(text_case("checksums::find_checksum", name, input));
    }
}

fn versions_text(out: &mut Vec<Case>) {
    let sha = "a".repeat(40);
    let docs: Vec<(&'static str, String)> = vec![
        (
            "pinned-uses-line",
            format!("jobs:\n  j:\n    steps:\n      - uses: actions/checkout@{sha}\n"),
        ),
        (
            "crlf",
            format!("steps:\r\n  - uses: actions/checkout@{sha}\r\n"),
        ),
        (
            "block-scalar-that-looks-like-a-uses-line",
            format!("run: |\n  - uses: actions/checkout@{sha}\n"),
        ),
        (
            "tab-in-indentation",
            format!("\t- uses: actions/checkout@{sha}\n"),
        ),
        (
            "quoted-uses-line",
            format!("      - \"uses\": \"actions/checkout@{sha}\"\n"),
        ),
        (
            "very-long-line",
            format!(
                "      - uses: actions/checkout@{sha} {}\n",
                "x".repeat(1_000_000)
            ),
        ),
        (
            "no-trailing-newline",
            format!("- uses: actions/checkout@{sha}"),
        ),
        ("empty", String::new()),
    ];
    for (name, input) in docs {
        out.push(text_case("versions::scan", name, input.clone()));
        out.push(text_case("versions::append_versions", name, input));
    }

    let pkl: Vec<(&'static str, String)> = vec![
        (
            "amends-line",
            format!(
                "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.5.0/pantheon-scaffold@{}#/Config.pkl\"\n",
                "b".repeat(64)
            ),
        ),
        (
            "amends-line-without-a-newline",
            format!(
                "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.5.0/pantheon-scaffold@{}#/Config.pkl\"",
                "b".repeat(64)
            ),
        ),
        (
            "crlf",
            format!(
                "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.5.0/pantheon-scaffold@{}\" \r\n",
                "b".repeat(64)
            ),
        ),
        (
            "import-without-a-checksum",
            "import \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.5.0/pantheon-scaffold@abc#/Tools.pkl\"\n".to_owned(),
        ),
        ("no-import-at-all", "name = \"x\"\n".to_owned()),
        ("very-long-line", format!("x {}\n", "y".repeat(1_000_000))),
        ("empty", String::new()),
    ];
    for (name, input) in pkl {
        out.push(text_case("pins::moved_imports", name, input));
    }
}

fn semver_text(out: &mut Vec<Case>) {
    let single: Vec<(&'static str, String)> = vec![
        ("empty", String::new()),
        ("major-only", "1".to_owned()),
        ("two-numbers", "1.2".to_owned()),
        ("leading-zero", "01.2.3".to_owned()),
        ("build-metadata", "1.2.3+build".to_owned()),
        ("pre-release", "1.2.3-rc.1".to_owned()),
        ("empty-pre-release-id", "1.2.3-".to_owned()),
        ("number-past-u64", "18446744073709551616.0.0".to_owned()),
        ("unicode", "1.2.3-é".to_owned()),
        ("v-prefix", "v1.2.3".to_owned()),
        ("surrounding-space", " 1.2.3".to_owned()),
        ("ten-thousand-digits", format!("{}.0.0", "9".repeat(10_000))),
    ];
    for (name, input) in single {
        out.push(text_case("semver::parse_semver", name, input));
    }

    let pairs: Vec<(&'static str, &str, &str)> = vec![
        ("equal", "1.0.0", "1.0.0"),
        ("pre-release-is-lower", "1.0.0-rc.1", "1.0.0"),
        (
            "numeric-pre-release-as-a-number",
            "1.0.0-10000000000000000000",
            "1.0.0-9",
        ),
        ("one-side-is-not-a-version", "nope", "1.0.0"),
        ("both-sides-empty", "", ""),
    ];
    for (name, a, b) in pairs {
        out.push(Case {
            parser: "semver::compare_semver",
            name,
            input: Input::Pair(a.to_owned(), b.to_owned()),
        });
    }
}

fn paths_text(out: &mut Vec<Case>) {
    let docs: Vec<(&'static str, String)> = vec![
        ("up-past-the-root", "../etc/passwd".to_owned()),
        ("one-up", "..".to_owned()),
        ("absolute", "/etc/passwd".to_owned()),
        ("tilde", "~/x".to_owned()),
        ("backslash", "a\\b".to_owned()),
        ("empty", String::new()),
        ("nul", "a\0b".to_owned()),
        ("only-dots", "...".to_owned()),
        ("current-folder", "./a".to_owned()),
        ("double-slash", "a//b".to_owned()),
        ("dot", ".".to_owned()),
        ("very-long", "a/".repeat(10_000)),
    ];
    for (name, input) in docs {
        out.push(text_case("paths::resolve_inside", name, input));
    }
}

fn release_lists(out: &mut Vec<Case>) {
    let release = |tag_name: &str, draft: bool, prerelease: bool| latest::Release {
        tag_name: tag_name.to_owned(),
        draft,
        prerelease,
    };
    let lists: Vec<(&'static str, Vec<latest::Release>)> = vec![
        (
            "tag-that-is-not-a-version",
            vec![release("nightly", false, false)],
        ),
        (
            "drafts-and-pre-releases",
            vec![
                release("v0.5.1", true, false),
                release("v0.5.0", false, true),
                release("v0.5.0", false, false),
            ],
        ),
        (
            "the-same-version-twice",
            vec![
                release("v0.5.0", false, false),
                release("v0.5.0", false, false),
            ],
        ),
        (
            "three-thousand-releases",
            (0..3_000)
                .map(|i| release(&format!("v0.0.{i}"), false, false))
                .collect(),
        ),
        ("empty", Vec::new()),
        ("tag-without-v", vec![release("0.5.0", false, false)]),
    ];
    for (name, releases) in lists {
        out.push(Case {
            parser: "latest::latest_version",
            name,
            input: Input::Releases(releases),
        });
    }
}
