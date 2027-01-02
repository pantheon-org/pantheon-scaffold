use super::*;
use std::fs;

const SLUG: &str = "someone/something";
const ALL: SecuritySettings = SecuritySettings {
    private_vulnerability_reporting: true,
    secret_scanning: true,
    secret_scanning_push_protection: true,
    dependabot_alerts: true,
};
const CHECK: Action = Action::Check;
const LIST: Action = Action::Apply { write: false };
const WRITE: Action = Action::Apply { write: true };

/// A public repository with every setting on, behind a fake `gh`. `set` changes one fact, `answer` replaces one answer.
struct Fake {
    dir: tempfile::TempDir,
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("state")).unwrap();
        let gh = dir.path().join("gh");
        fs::write(&gh, include_str!("../../tests/data/fake-gh-settings.sh")).unwrap();
        crate::testutil::settle(&gh);
        let fake = Self { dir };
        for (name, value) in [
            ("slug", SLUG),
            ("private", "false"),
            ("archived", "false"),
            ("scanning", "enabled"),
            ("push", "enabled"),
            ("alerts", "on"),
            ("reporting", "true"),
        ] {
            fake.set(name, value);
        }
        fake
    }

    /// Every setting off.
    fn off() -> Self {
        let fake = Self::new();
        fake.set("scanning", "disabled");
        fake.set("push", "disabled");
        fake.set("alerts", "off");
        fake.set("reporting", "false");
        fake
    }

    fn set(&self, name: &str, value: &str) {
        fs::write(self.dir.path().join("state").join(name), value).unwrap();
    }

    fn remove(&self, name: &str) {
        fs::remove_file(self.dir.path().join("state").join(name)).unwrap();
    }

    fn answer(&self, call: &str, status: &str, body: &str) {
        self.set(call, &format!("{status}\n{body}\n"));
    }

    fn run(&self, action: Action, wanted: &SecuritySettings) -> Ran {
        self.run_as(action, wanted, None)
    }

    fn run_as(&self, action: Action, wanted: &SecuritySettings, job: Option<&str>) -> Ran {
        let program = self.dir.path().join("gh").display().to_string();
        let target = Target {
            repository: SLUG,
            root: self.dir.path(),
            program: &program,
            job,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(action, wanted, &target, &mut out, &mut err);
        Ran {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.path().join("state/log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The calls that change something.
    fn writes(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|call| call.contains("--method"))
            .collect()
    }
}

/// The line of the report about `option`.
fn line<'a>(text: &'a str, option: &str) -> &'a str {
    text.lines()
        .find(|line| {
            line.split_whitespace()
                .any(|word| word.trim_end_matches(':') == option)
        })
        .unwrap_or_else(|| panic!("no line about {option} in:\n{text}"))
}

#[test]
fn check_passes_when_every_wanted_setting_is_on() {
    let fake = Fake::new();
    let ran = fake.run(CHECK, &ALL);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""), "{}", ran.out);
    assert_eq!(
        ran.out,
        "GitHub security settings of someone/something\n\
         on           privateVulnerabilityReporting\n\
         on           secretScanning\n\
         on           secretScanningPushProtection\n\
         on           dependabotAlerts\n\
         settings ok: 4 wanted setting(s) are on\n"
    );
    assert!(fake.writes().is_empty());
}

#[test]
fn check_names_each_setting_that_is_off_and_exits_4() {
    for (file, value, option) in [
        ("reporting", "false", "privateVulnerabilityReporting"),
        ("scanning", "disabled", "secretScanning"),
        ("push", "disabled", "secretScanningPushProtection"),
        ("alerts", "off", "dependabotAlerts"),
    ] {
        let fake = Fake::new();
        fake.set(file, value);
        let ran = fake.run(CHECK, &ALL);
        assert_eq!(ran.code, 4, "{option}: {}{}", ran.out, ran.err);
        assert!(line(&ran.out, option).starts_with("off "), "{}", ran.out);
        assert_eq!(ran.out.matches("\non ").count(), 3, "{}", ran.out);
        assert!(
            ran.err.contains("1 wanted setting(s) are not on")
                && ran.err.contains("settings apply --write"),
            "{}",
            ran.err
        );
        assert!(!ran.out.contains("settings ok"), "{}", ran.out);
        assert!(fake.writes().is_empty());
    }
}

#[test]
fn a_setting_that_is_not_asked_for_is_neither_read_nor_changed() {
    let fake = Fake::off();
    let wanted = SecuritySettings {
        private_vulnerability_reporting: false,
        dependabot_alerts: false,
        ..ALL
    };
    let ran = fake.run(CHECK, &wanted);
    assert_eq!(ran.code, 4);
    assert!(line(&ran.out, "dependabotAlerts").starts_with("not asked "));
    let ran = fake.run(WRITE, &wanted);
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
    assert!(
        ran.out.contains("settings ok: 2 wanted setting(s) are on"),
        "{}",
        ran.out
    );
    let calls = fake.calls().join("\n");
    assert!(
        !calls.contains("vulnerability-alerts")
            && !calls.contains("private-vulnerability-reporting"),
        "{calls}"
    );
}

#[test]
fn a_setting_left_out_that_is_on_stays_on() {
    let fake = Fake::new();
    let wanted = SecuritySettings {
        dependabot_alerts: false,
        ..ALL
    };
    assert_eq!(fake.run(WRITE, &wanted).code, 0);
    assert!(fake.writes().is_empty());
}

#[test]
fn asking_for_nothing_makes_no_call_and_says_so() {
    let fake = Fake::new();
    let none = SecuritySettings {
        private_vulnerability_reporting: false,
        secret_scanning: false,
        secret_scanning_push_protection: false,
        dependabot_alerts: false,
    };
    for action in [CHECK, LIST, WRITE] {
        let ran = fake.run(action, &none);
        assert_eq!(ran.code, 0);
        assert!(
            ran.out.contains("asks for no security setting"),
            "{}",
            ran.out
        );
    }
    assert!(fake.calls().is_empty());
}

/// Without administrator rights GitHub hides the block and answers a plain "Not Found" for the alerts, on a public repository too.
#[test]
fn without_administrator_rights_check_cannot_tell_and_never_reports_a_match() {
    let fake = Fake::new();
    fake.remove("scanning");
    fake.answer(
        "GET-vulnerability-alerts",
        "404 Not Found",
        r#"{"message":"Not Found"}"#,
    );
    let ran = fake.run(CHECK, &ALL);
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    for option in [
        "secretScanning",
        "secretScanningPushProtection",
        "dependabotAlerts",
    ] {
        assert!(
            line(&ran.out, option).starts_with("cannot tell "),
            "{}",
            ran.out
        );
    }
    assert!(line(&ran.out, "dependabotAlerts").contains("GitHub answered 404: Not Found"));
    assert!(
        ran.err.contains("3 setting(s) could not be read")
            && ran.err.contains("administrator")
            && ran.err.contains("GH_TOKEN"),
        "{}",
        ran.err
    );
    assert!(!ran.out.contains("settings ok"));
}

#[test]
fn cannot_tell_wins_over_off() {
    let fake = Fake::new();
    fake.set("reporting", "false");
    fake.answer(
        "GET-vulnerability-alerts",
        "403 Forbidden",
        r#"{"message":"Resource not accessible by personal access token"}"#,
    );
    let ran = fake.run(CHECK, &ALL);
    assert_eq!(ran.code, 1);
    assert!(
        line(&ran.out, "dependabotAlerts").contains("Resource not accessible"),
        "{}",
        ran.out
    );
}

/// An administrator of a private repository without GitHub Secret Protection does not get the block either.
#[test]
fn a_private_repository_without_the_paid_feature_is_not_offered_it() {
    for alerts in ["on", "off"] {
        let fake = Fake::new();
        fake.set("private", "true");
        fake.set("alerts", alerts);
        fake.remove("scanning");
        let ran = fake.run(CHECK, &ALL);
        assert_eq!(ran.code, 4, "{}{}", ran.out, ran.err);
        // `apply` cannot turn on what GitHub does not offer, so it is named only when something else is off.
        assert_eq!(
            ran.err.contains("settings apply"),
            alerts == "off",
            "{}",
            ran.err
        );
        let scanning = line(&ran.out, "secretScanning");
        assert!(
            scanning.starts_with("not offered ")
                && scanning.contains("GitHub Secret Protection")
                && scanning.contains("options.securitySettings.secretScanning ")
                && scanning.contains("options.securitySettings.secretScanningPushProtection"),
            "{scanning}"
        );
        let reporting = line(&ran.out, "privateVulnerabilityReporting");
        assert!(
            reporting.starts_with("not offered ")
                && reporting.contains("options.securitySettings.privateVulnerabilityReporting"),
            "{reporting}"
        );
        assert!(
            !fake
                .calls()
                .join("\n")
                .contains("private-vulnerability-reporting")
        );
    }
}

/// Whether the person may see the block is known from the alerts, which are then read although nobody asked for them.
#[test]
fn a_private_repository_is_asked_for_proof_of_access_when_the_alerts_are_not_wanted() {
    let wanted = SecuritySettings {
        dependabot_alerts: false,
        private_vulnerability_reporting: false,
        ..ALL
    };
    let fake = Fake::new();
    fake.set("private", "true");
    fake.remove("scanning");
    assert_eq!(fake.run(CHECK, &wanted).code, 4);
    fake.answer(
        "GET-vulnerability-alerts",
        "404 Not Found",
        r#"{"message":"Not Found"}"#,
    );
    let ran = fake.run(CHECK, &wanted);
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
}

#[test]
fn one_scanning_setting_is_enough_to_ask_a_private_repository_for_proof_of_access() {
    let none = SecuritySettings {
        private_vulnerability_reporting: false,
        secret_scanning: false,
        secret_scanning_push_protection: false,
        dependabot_alerts: false,
    };
    for wanted in [
        SecuritySettings {
            secret_scanning: true,
            ..none.clone()
        },
        SecuritySettings {
            secret_scanning_push_protection: true,
            ..none.clone()
        },
    ] {
        let fake = Fake::new();
        fake.set("private", "true");
        fake.remove("scanning");
        let ran = fake.run(CHECK, &wanted);
        assert_eq!(ran.code, 4, "{}{}", ran.out, ran.err);
    }
}

#[test]
fn a_private_repository_that_shows_its_scanning_is_not_asked_for_proof() {
    let fake = Fake::new();
    fake.set("private", "true");
    let wanted = SecuritySettings {
        private_vulnerability_reporting: false,
        dependabot_alerts: false,
        ..ALL
    };
    assert_eq!(fake.run(CHECK, &wanted).code, 0);
    let calls = fake.calls().join("\n");
    assert!(!calls.contains("vulnerability-alerts"), "{calls}");
}

/// The body of an answer that is not a success proves nothing, whatever it holds.
#[test]
fn a_failed_answer_that_names_a_state_is_cannot_tell() {
    for body in [r#"{"enabled":true}"#, r#"{"enabled":false}"#] {
        let fake = Fake::new();
        fake.answer(
            "GET-private-vulnerability-reporting",
            "500 Internal Server Error",
            body,
        );
        let ran = fake.run(CHECK, &ALL);
        assert_eq!(ran.code, 1, "{body}: {}{}", ran.out, ran.err);
        assert!(line(&ran.out, "privateVulnerabilityReporting").starts_with("cannot tell "));
    }
}

#[test]
fn an_answer_that_is_not_a_known_one_is_cannot_tell() {
    for (call, status, body, option) in [
        (
            "GET-private-vulnerability-reporting",
            "422 Unprocessable Entity",
            r#"{"message":"Repository must be public and not archived"}"#,
            "privateVulnerabilityReporting",
        ),
        (
            "GET-private-vulnerability-reporting",
            "200 OK",
            "{}",
            "privateVulnerabilityReporting",
        ),
        // Not the 204 GitHub documents, and not the "disabled" 404: the text decides, and this one is neither.
        ("GET-vulnerability-alerts", "200 OK", "", "dependabotAlerts"),
        (
            "GET-vulnerability-alerts",
            "500 Internal Server Error",
            r#"{"message":"Vulnerability alerts are disabled."}"#,
            "dependabotAlerts",
        ),
    ] {
        let fake = Fake::new();
        fake.answer(call, status, body);
        let ran = fake.run(CHECK, &ALL);
        assert_eq!(ran.code, 1, "{call} {status}: {}{}", ran.out, ran.err);
        assert!(
            line(&ran.out, option).starts_with("cannot tell "),
            "{}",
            ran.out
        );
    }
    let fake = Fake::new();
    fake.set("push", "something new");
    let ran = fake.run(CHECK, &ALL);
    assert_eq!(ran.code, 1);
    assert!(line(&ran.out, "secretScanningPushProtection").contains("something new"));
}

#[test]
fn a_repository_that_cannot_be_read_is_an_error() {
    let fake = Fake::new();
    fake.set("slug", "someone/else");
    let ran = fake.run(CHECK, &ALL);
    assert_eq!((ran.code, ran.out.as_str()), (1, ""));
    assert!(
        ran.err
            .contains("someone/something could not be read: GitHub answered 404: Not Found"),
        "{}",
        ran.err
    );
}

#[test]
fn a_gh_that_is_signed_out_or_missing_is_an_error_with_its_own_words() {
    let fake = Fake::new();
    fake.set("signed-out", "");
    let ran = fake.run(CHECK, &ALL);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("gh auth login"), "{}", ran.err);

    fs::remove_file(fake.dir.path().join("gh")).unwrap();
    let ran = fake.run(CHECK, &ALL);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("could not be started"), "{}", ran.err);
}

#[test]
fn every_call_names_the_repository_and_github_com() {
    let fake = Fake::off();
    fake.run(WRITE, &ALL);
    let calls = fake.calls();
    assert!(calls.len() > 6, "{calls:?}");
    for call in calls {
        assert!(
            call.starts_with("api --hostname github.com --include ")
                && call.contains("repos/someone/something"),
            "{call}"
        );
    }
}

/// A repository that was renamed answers under its new name, which is the one the report and the later calls use.
#[test]
fn a_renamed_repository_is_reported_under_its_new_name() {
    let fake = Fake::new();
    fake.answer(
        "GET-something",
        "200 OK",
        r#"{"full_name":"someone/new","private":false,"archived":false}"#,
    );
    let ran = fake.run(CHECK, &ALL);
    assert!(ran.out.contains("settings of someone/new\n"), "{}", ran.out);
    assert!(
        fake.calls()
            .iter()
            .any(|c| c.ends_with("repos/someone/new/vulnerability-alerts"))
    );
}

#[test]
fn apply_without_write_lists_what_it_would_turn_on_and_changes_nothing() {
    let fake = Fake::off();
    let ran = fake.run(LIST, &ALL);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""), "{}", ran.out);
    for (option, effect) in [
        ("privateVulnerabilityReporting", "in private"),
        ("secretScanning", "history"),
        ("secretScanningPushProtection", "refuses a push"),
        ("dependabotAlerts", "pull request"),
    ] {
        let would = ran
            .out
            .lines()
            .find(|l| l.starts_with(&format!("would turn on {option}: ")))
            .unwrap_or_else(|| panic!("{option}: {}", ran.out));
        assert!(would.contains(effect), "{would}");
    }
    assert!(
        ran.out.ends_with(
            "dry run: nothing was changed. Run again with --write to turn on 4 setting(s).\n"
        ),
        "{}",
        ran.out
    );
    assert!(fake.writes().is_empty());
}

#[test]
fn apply_without_write_exits_1_when_a_setting_cannot_be_told() {
    let fake = Fake::off();
    fake.answer(
        "GET-vulnerability-alerts",
        "404 Not Found",
        r#"{"message":"Not Found"}"#,
    );
    let ran = fake.run(LIST, &ALL);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("1 setting(s) could not be read"));
    assert!(ran.out.contains("would turn on secretScanning: "));
    assert!(!ran.out.contains("would turn on dependabotAlerts"));
}

#[test]
fn apply_with_nothing_to_turn_on_says_so() {
    let fake = Fake::new();
    let ran = fake.run(LIST, &ALL);
    assert_eq!(ran.code, 0);
    assert!(
        ran.out.ends_with("nothing to turn on\n") && !ran.out.contains("dry run"),
        "{}",
        ran.out
    );
}

#[test]
fn apply_with_write_turns_on_what_is_off_and_a_second_run_changes_nothing() {
    let fake = Fake::off();
    let ran = fake.run(WRITE, &ALL);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""), "{}", ran.out);
    let api = "api --hostname github.com --include";
    assert_eq!(
        fake.writes(),
        vec![
            format!("{api} --method PUT repos/{SLUG}/private-vulnerability-reporting"),
            format!(
                "{api} --method PATCH repos/{SLUG} -f security_and_analysis[secret_scanning][status]=enabled"
            ),
            format!(
                "{api} --method PATCH repos/{SLUG} -f security_and_analysis[secret_scanning_push_protection][status]=enabled"
            ),
            format!("{api} --method PUT repos/{SLUG}/vulnerability-alerts"),
        ]
    );
    assert_eq!(ran.out.matches("turned on ").count(), 4, "{}", ran.out);
    assert!(
        ran.out
            .ends_with("settings ok: 4 wanted setting(s) are on\n"),
        "{}",
        ran.out
    );

    let ran = fake.run(WRITE, &ALL);
    assert_eq!(ran.code, 0);
    assert!(!ran.out.contains("turned on "), "{}", ran.out);
    assert_eq!(fake.writes().len(), 4, "the second run made no write");
}

#[test]
fn apply_turns_on_only_what_is_off() {
    let fake = Fake::new();
    fake.set("push", "disabled");
    assert_eq!(fake.run(WRITE, &ALL).code, 0);
    let writes = fake.writes();
    assert_eq!(writes.len(), 1);
    assert!(writes[0].contains("secret_scanning_push_protection"));
}

#[test]
fn a_refused_call_is_exit_1_and_the_others_still_go_ahead() {
    let fake = Fake::off();
    fake.answer(
        "PATCH-something",
        "422 Unprocessable Entity",
        r#"{"message":"Enforced by the organisation"}"#,
    );
    let ran = fake.run(WRITE, &ALL);
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    assert!(
        line(&ran.err, "secretScanning")
            .contains("GitHub answered 422: Enforced by the organisation"),
        "{}",
        ran.err
    );
    assert!(
        line(&ran.err, "secretScanningPushProtection").contains("needs secretScanning"),
        "{}",
        ran.err
    );
    // One PATCH: push protection is not tried once secret scanning was refused.
    assert_eq!(fake.writes().len(), 3, "{:?}", fake.writes());
    assert!(ran.out.contains("turned on dependabotAlerts"));
    assert!(!ran.out.contains("settings ok"));
}

#[test]
fn a_refused_push_protection_does_not_undo_secret_scanning() {
    let fake = Fake::new();
    fake.set("push", "disabled");
    fake.answer(
        "PATCH-something",
        "403 Forbidden",
        r#"{"message":"Must have admin rights to Repository."}"#,
    );
    let ran = fake.run(WRITE, &ALL);
    assert_eq!(ran.code, 1);
    assert_eq!(fake.writes().len(), 1);
    assert!(line(&ran.err, "secretScanningPushProtection").contains("admin rights"));
}

#[test]
fn a_setting_that_cannot_be_told_is_left_alone_and_the_others_go_ahead() {
    let fake = Fake::off();
    fake.answer(
        "GET-vulnerability-alerts",
        "404 Not Found",
        r#"{"message":"Not Found"}"#,
    );
    let ran = fake.run(WRITE, &ALL);
    assert_eq!(ran.code, 1);
    assert_eq!(ran.out.matches("turned on ").count(), 3, "{}", ran.out);
    assert!(
        !fake.writes().join("\n").contains("vulnerability-alerts"),
        "{:?}",
        fake.writes()
    );
}

/// GitHub may accept the alerts with a 202 and do the work afterwards.
#[test]
fn a_change_github_has_accepted_but_not_made_yet_is_exit_4() {
    let fake = Fake::new();
    fake.set("alerts", "off");
    fake.set("later", "");
    let ran = fake.run(WRITE, &ALL);
    assert_eq!(ran.code, 4, "{}{}", ran.out, ran.err);
    assert!(ran.out.contains("accepted dependabotAlerts"), "{}", ran.out);
    assert!(
        ran.err.contains("settings check") && ran.err.contains("does not show"),
        "{}",
        ran.err
    );
}

#[test]
fn settings_that_cannot_be_read_again_after_a_change_are_exit_1() {
    let fake = Fake::new();
    fake.set("alerts", "off");
    fake.set("lost-after-write", "");
    let ran = fake.run(WRITE, &ALL);
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    assert!(ran.out.contains("turned on dependabotAlerts"));
    assert!(ran.err.contains("could not be read again"), "{}", ran.err);
    assert!(!ran.out.contains("settings ok"), "{}", ran.out);
}

#[test]
fn apply_on_a_private_repository_turns_on_what_it_is_offered_and_exits_4() {
    let fake = Fake::new();
    fake.set("private", "true");
    fake.set("alerts", "off");
    fake.remove("scanning");
    let ran = fake.run(WRITE, &ALL);
    assert_eq!(ran.code, 4, "{}{}", ran.out, ran.err);
    assert_eq!(fake.writes().len(), 1);
    assert!(
        ran.err.contains("3 wanted setting(s) are not on"),
        "{}",
        ran.err
    );
    assert!(!ran.err.contains("does not show"), "{}", ran.err);
}

#[test]
fn an_archived_repository_gets_no_call_that_changes_it() {
    for action in [LIST, WRITE] {
        let fake = Fake::off();
        fake.set("archived", "true");
        let ran = fake.run(action, &ALL);
        assert_eq!(ran.code, 1);
        assert!(ran.err.contains("is archived"), "{}", ran.err);
        assert!(fake.writes().is_empty());
    }
    let fake = Fake::new();
    fake.set("archived", "true");
    assert_eq!(fake.run(WRITE, &ALL).code, 0, "nothing is off");
}

/// The log of a workflow on a public repository is public, so it must not say which protection is missing.
#[test]
fn in_github_actions_a_public_repository_is_refused_and_a_private_one_is_not() {
    for action in [CHECK, LIST, WRITE] {
        let fake = Fake::off();
        let ran = fake.run_as(action, &ALL, Some(SLUG));
        assert_eq!((ran.code, ran.out.as_str()), (3, ""));
        assert!(ran.err.contains("the log is public"), "{}", ran.err);
        for setting in Setting::ALL {
            assert!(!ran.err.contains(setting.option()), "{}", ran.err);
        }
        assert!(fake.writes().is_empty());
    }
    let fake = Fake::new();
    fake.set("private", "true");
    let wanted = SecuritySettings {
        private_vulnerability_reporting: false,
        ..ALL
    };
    assert_eq!(fake.run_as(CHECK, &wanted, Some(SLUG)).code, 0);
    // The log belongs to the repository of the job, which can be a public one.
    for job in ["someone/else", ""] {
        let ran = fake.run_as(CHECK, &wanted, Some(job));
        assert_eq!((ran.code, ran.out.as_str()), (3, ""), "{job:?}");
    }
}

/// A visibility GitHub did not say is taken as public in Actions: the refusal is the safe side.
#[test]
fn in_github_actions_an_unknown_visibility_is_refused() {
    let fake = Fake::new();
    fake.answer("GET-something", "200 OK", r#"{"archived":false}"#);
    assert_eq!(fake.run_as(CHECK, &ALL, Some(SLUG)).code, 3);
}

#[test]
fn an_answer_is_read_from_the_status_line_and_the_body_after_the_headers() {
    let read = |text: &str| parse_answer(text).map(|a| (a.status, a.body));
    assert_eq!(
        read("HTTP/2.0 200 OK\nA: b\r\n\r\n{\"a\":\n\n1}"),
        Some((200, serde_json::json!({"a": 1})))
    );
    assert_eq!(
        read("HTTP/1.1 204 No Content\n\r\n"),
        Some((204, Value::Null))
    );
    assert_eq!(
        read("HTTP/2.0 502 Bad Gateway\r\n\r\n<html>"),
        Some((502, Value::Null))
    );
    for text in ["", "{}", "HTTP/2.0", "HTTP/2.0 abc", "FTP/1 200 OK"] {
        assert_eq!(read(text), None, "{text:?}");
    }
}

#[test]
fn a_package_that_declares_the_settings_is_pointed_at_the_check() {
    let mut contract = crate::testutil::contract_of(vec![]);
    assert_eq!(hint(&contract), None);
    contract.security_settings = Some(ALL);
    assert!(hint(&contract).unwrap().contains("settings check"));
}

#[test]
fn a_gh_that_could_not_be_started_is_the_source() {
    use std::error::Error;
    let start = GhError::Start(std::io::Error::other("boom"));
    assert_eq!(start.source().unwrap().to_string(), "boom");
    let refused = GhError::Refused {
        status: 404,
        message: "gone".into(),
    };
    assert!(refused.source().is_none());
    assert_eq!(refused.to_string(), "GitHub answered 404: gone");
}
