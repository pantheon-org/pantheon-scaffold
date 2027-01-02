//! `pantheon-scaffold settings`: compares the GitHub security settings a config asks for with the ones the repository has, and turns
//! on what is missing (#1000). Every call goes through `gh`, with the sign-in of the person who runs it: no workflow could hold the
//! administrator permission, or keep the answer out of a public log.
//!
//! A setting is reported as on or off only when GitHub said so. GitHub hides these settings from an account without administrator
//! rights and answers "Not Found" both for "off" and for "you may not see this", so anything else is "cannot tell", never a match.
//! Nothing here turns a setting off.

use std::io::Write;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::contract::{Contract, SecuritySettings};

#[cfg(test)]
mod tests;

/// Every wanted setting is on.
const MATCH: i32 = 0;
/// A setting could not be told, a call was refused, or the repository could not be read.
const FAILED: i32 = 1;
/// The command does not run here.
const REFUSED: i32 = 3;
/// A wanted setting is not on.
const DIFFERENT: i32 = 4;

/// What GitHub answers, with a 404, when the Dependabot alerts are off and the account may know it.
const ALERTS_ARE_OFF: &str = "Vulnerability alerts are disabled.";

/// One of the settings a config can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    PrivateReporting,
    SecretScanning,
    PushProtection,
    DependabotAlerts,
}

impl Setting {
    /// In the order they are reported and turned on: push protection needs secret scanning first.
    const ALL: [Self; 4] = [
        Self::PrivateReporting,
        Self::SecretScanning,
        Self::PushProtection,
        Self::DependabotAlerts,
    ];

    /// Its name in `options.securitySettings`.
    fn option(self) -> &'static str {
        match self {
            Self::PrivateReporting => "privateVulnerabilityReporting",
            Self::SecretScanning => "secretScanning",
            Self::PushProtection => "secretScanningPushProtection",
            Self::DependabotAlerts => "dependabotAlerts",
        }
    }

    fn wanted(self, settings: &SecuritySettings) -> bool {
        match self {
            Self::PrivateReporting => settings.private_vulnerability_reporting,
            Self::SecretScanning => settings.secret_scanning,
            Self::PushProtection => settings.secret_scanning_push_protection,
            Self::DependabotAlerts => settings.dependabot_alerts,
        }
    }

    /// What changes for the people who use the repository once it is on.
    fn effect(self) -> &'static str {
        match self {
            Self::PrivateReporting => {
                "anyone can report a vulnerability to the maintainers in private"
            }
            Self::SecretScanning => {
                "GitHub looks for secrets in the content and the history, and opens an alert for each one"
            }
            Self::PushProtection => "GitHub refuses a push that contains a secret it recognises",
            Self::DependabotAlerts => {
                "GitHub opens an alert for each vulnerable dependency, and Renovate, where it may read the alerts, opens a pull request for each at once, outside its schedule"
            }
        }
    }

    /// The path under `repos/<owner>/<name>` and the arguments of the call that turns it on.
    fn turn_on(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::PrivateReporting => ("/private-vulnerability-reporting", &["--method", "PUT"]),
            Self::DependabotAlerts => ("/vulnerability-alerts", &["--method", "PUT"]),
            Self::SecretScanning => (
                "",
                &[
                    "--method",
                    "PATCH",
                    "-f",
                    "security_and_analysis[secret_scanning][status]=enabled",
                ],
            ),
            Self::PushProtection => (
                "",
                &[
                    "--method",
                    "PATCH",
                    "-f",
                    "security_and_analysis[secret_scanning_push_protection][status]=enabled",
                ],
            ),
        }
    }
}

/// What GitHub says about one setting.
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    On,
    Off,
    /// GitHub does not have it for this repository: why, and what to do.
    NotOffered(&'static str),
    /// GitHub did not say: what it answered.
    Unknown(String),
}

/// What the command was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Compare, and change nothing.
    Check,
    /// Turn on what is missing, or list it without `write`.
    Apply { write: bool },
}

/// The repository the command works on, and how it reaches it.
#[derive(Debug, Clone, Copy)]
pub struct Target<'a> {
    /// `owner/name` on github.com. It is named in every call, so `GH_REPO` and the repository `gh` would choose for a fork play no part.
    pub repository: &'a str,
    /// Where `gh` runs.
    pub root: &'a Path,
    /// The `gh` program.
    pub program: &'a str,
    /// In a GitHub Actions job, the `owner/name` the job runs for, whose log this output goes to; empty when it is not known.
    pub job: Option<&'a str>,
}

/// One answer of the GitHub API.
#[derive(Debug)]
struct Answer {
    status: u16,
    /// `null` when the answer has no body, or one that is not JSON.
    body: Value,
}

impl Answer {
    fn accepted(&self) -> bool {
        (200..300).contains(&self.status)
    }

    fn message(&self) -> &str {
        self.body["message"].as_str().unwrap_or("no message")
    }

    /// The answer in a sentence, for a person.
    fn told(&self) -> String {
        format!("GitHub answered {}: {}", self.status, self.message())
    }
}

/// The status and the body in what `gh api --include` prints, or `None` when it printed no answer.
fn parse_answer(text: &str) -> Option<Answer> {
    let mut lines = text.lines();
    let status = lines
        .next()?
        .strip_prefix("HTTP/")?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    let body: Vec<&str> = lines.skip_while(|line| !line.is_empty()).collect();
    Some(Answer {
        status,
        body: serde_json::from_str(&body.join("\n")).unwrap_or(Value::Null),
    })
}

/// Why GitHub gave no usable answer.
#[derive(Debug)]
enum GhError {
    /// `gh` could not be started.
    Start(std::io::Error),
    /// `gh` printed no answer.
    NoAnswer { said: String },
    /// GitHub answered with a status that is not a success.
    Refused { status: u16, message: String },
}

impl std::fmt::Display for GhError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Start(e) => write!(
                f,
                "the GitHub CLI, `gh`, could not be started: {e}. Install it from https://cli.github.com and sign in with `gh auth login`"
            ),
            Self::NoAnswer { said } => write!(f, "`gh` gave no answer from GitHub: {said}"),
            Self::Refused { status, message } => {
                write!(f, "GitHub answered {status}: {message}")
            }
        }
    }
}

impl std::error::Error for GhError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start(e) => Some(e),
            Self::NoAnswer { .. } | Self::Refused { .. } => None,
        }
    }
}

/// The repository as GitHub describes it.
struct Repository {
    /// `owner/name` as it is now, which differs from the one asked for after a rename.
    name: String,
    /// `false` only when GitHub said it is not public.
    public: bool,
    archived: bool,
    /// `security_and_analysis`, or `null` when GitHub left it out.
    analysis: Value,
}

impl Target<'_> {
    /// Calls the API at `path` and returns its answer, whatever its status. `gh` exits non-zero for an answer that is not a success and
    /// still prints it, so the exit code is not read.
    fn call(&self, path: &str, args: &[&str]) -> Result<Answer, GhError> {
        let method = args.iter().take(2);
        let fields = args.iter().skip(2);
        let output = Command::new(self.program)
            .args(["api", "--hostname", "github.com", "--include"])
            .args(method)
            .arg(path)
            .args(fields)
            .current_dir(self.root)
            .output()
            .map_err(GhError::Start)?;
        parse_answer(&String::from_utf8_lossy(&output.stdout)).ok_or_else(|| GhError::NoAnswer {
            said: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        })
    }

    fn repository(&self) -> Result<Repository, GhError> {
        let answer = self.call(&format!("repos/{}", self.repository), &[])?;
        if !answer.accepted() {
            return Err(GhError::Refused {
                status: answer.status,
                message: answer.message().to_owned(),
            });
        }
        Ok(Repository {
            name: answer.body["full_name"]
                .as_str()
                .unwrap_or(self.repository)
                .to_owned(),
            public: answer.body["private"] != Value::Bool(true),
            archived: answer.body["archived"] == Value::Bool(true),
            analysis: answer.body["security_and_analysis"].clone(),
        })
    }

    fn alerts(&self, repository: &Repository) -> State {
        match self.call(
            &format!("repos/{}/vulnerability-alerts", repository.name),
            &[],
        ) {
            Err(error) => State::Unknown(error.to_string()),
            Ok(answer) if answer.status == 204 => State::On,
            Ok(answer) if answer.status == 404 && answer.message() == ALERTS_ARE_OFF => State::Off,
            Ok(answer) => State::Unknown(answer.told()),
        }
    }

    fn private_reporting(&self, repository: &Repository) -> State {
        if !repository.public {
            return State::NotOffered(
                "GitHub has it on public repositories only; set options.securitySettings.privateVulnerabilityReporting to false",
            );
        }
        let path = format!("repos/{}/private-vulnerability-reporting", repository.name);
        match self.call(&path, &[]) {
            Err(error) => State::Unknown(error.to_string()),
            Ok(answer) => match answer.body["enabled"] {
                Value::Bool(true) if answer.accepted() => State::On,
                Value::Bool(false) if answer.accepted() => State::Off,
                _ => State::Unknown(answer.told()),
            },
        }
    }

    /// The state of each wanted setting, in order.
    fn states(&self, repository: &Repository, wanted: &SecuritySettings) -> Vec<(Setting, State)> {
        let is_wanted = |setting: Setting| setting.wanted(wanted);
        // GitHub leaves `security_and_analysis` out for an account that may not see it, and for an administrator of a private repository
        // without the paid feature. Only an answer about the alerts tells the two apart, so they are read for that too.
        let scans = is_wanted(Setting::SecretScanning) || is_wanted(Setting::PushProtection);
        let needs_proof = scans && !repository.public && repository.analysis.is_null();
        let alerts =
            (is_wanted(Setting::DependabotAlerts) || needs_proof).then(|| self.alerts(repository));
        let has_access = matches!(alerts, Some(State::On | State::Off));
        Setting::ALL
            .into_iter()
            .filter(|setting| is_wanted(*setting))
            .map(|setting| {
                let state = match setting {
                    Setting::PrivateReporting => self.private_reporting(repository),
                    Setting::SecretScanning => {
                        analysis_state(repository, "secret_scanning", has_access)
                    }
                    Setting::PushProtection => {
                        analysis_state(repository, "secret_scanning_push_protection", has_access)
                    }
                    Setting::DependabotAlerts => alerts
                        .clone()
                        .expect("the alerts were read because they are wanted"),
                };
                (setting, state)
            })
            .collect()
    }
}

/// The state of one member of `security_and_analysis`.
fn analysis_state(repository: &Repository, member: &str, has_access: bool) -> State {
    match repository.analysis[member]["status"].as_str() {
        Some("enabled") => State::On,
        Some("disabled") => State::Off,
        Some(other) => State::Unknown(format!("GitHub answered with the status {other:?}")),
        None if has_access && !repository.public => State::NotOffered(
            "a repository that is not public needs GitHub Secret Protection; turn it on for the repository, or set options.securitySettings.secretScanning and options.securitySettings.secretScanningPushProtection to false",
        ),
        None => State::Unknown("GitHub does not show it to this account".to_owned()),
    }
}

/// Runs `settings check` or `settings apply` and returns the exit code: 0 when every wanted setting is on (or, without `write`, when
/// what is missing was listed), 1 when a setting could not be told, a call was refused or the repository could not be read, 3 when the
/// command does not run here, 4 when a wanted setting is off, not offered or not showing yet.
pub fn run(
    action: Action,
    wanted: &SecuritySettings,
    target: &Target<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if Setting::ALL.iter().all(|setting| !setting.wanted(wanted)) {
        say(
            out,
            "this repository asks for no security setting (options.securitySettings), so there is nothing to compare",
        );
        return MATCH;
    }
    let repository = match target.repository() {
        Ok(repository) => repository,
        Err(message) => {
            say(
                err,
                &format!("error: {} could not be read: {message}", target.repository),
            );
            return FAILED;
        }
    };
    // The log is as public as the job's repository. Only a private repository's own job is known to have a private one.
    let could_be_public =
        |job: &str| repository.public || !job.eq_ignore_ascii_case(&repository.name);
    if target.job.is_some_and(could_be_public) {
        say(
            err,
            "refused: this is a GitHub Actions job, and unless it is a private repository's own job the log is public: it would show which protection is missing. Run it on your own machine",
        );
        return REFUSED;
    }
    let states = target.states(&repository, wanted);
    say(
        out,
        &format!("GitHub security settings of {}", repository.name),
    );
    report(&states, out);
    match action {
        Action::Check => verdict(&states, None, out, err),
        Action::Apply { write } => {
            let off: Vec<Setting> = states
                .iter()
                .filter(|(_, state)| *state == State::Off)
                .map(|(setting, _)| *setting)
                .collect();
            if repository.archived && !off.is_empty() {
                say(
                    err,
                    &format!(
                        "error: {} is archived, and GitHub refuses a change to it. Unarchive it first",
                        repository.name
                    ),
                );
                return FAILED;
            }
            if write {
                turn_on(target, &repository, wanted, states, &off, out, err)
            } else {
                list(&states, &off, out, err)
            }
        }
    }
}

fn say(to: &mut dyn Write, line: &str) {
    let _ = writeln!(to, "{line}");
}

/// One line for each setting, wanted or not.
fn report(states: &[(Setting, State)], out: &mut dyn Write) {
    for setting in Setting::ALL {
        let option = setting.option();
        let found = states.iter().find(|(s, _)| *s == setting);
        let line = match found.map(|(_, state)| state) {
            Some(State::On) => format!("{:<12} {option}", "on"),
            Some(State::Off) => format!("{:<12} {option}", "off"),
            Some(State::NotOffered(why)) => format!("{:<12} {option}: {why}", "not offered"),
            Some(State::Unknown(why)) => format!("{:<12} {option}: {why}", "cannot tell"),
            None => format!("{:<12} {option}", "not asked"),
        };
        say(out, &line);
    }
}

/// Says how many settings could not be told, and why that is likely. Returns whether there was one.
fn complain_unknown(states: &[(Setting, State)], err: &mut dyn Write) -> bool {
    let unknown = states
        .iter()
        .filter(|(_, state)| matches!(state, State::Unknown(_)))
        .count();
    if unknown > 0 {
        say(
            err,
            &format!(
                "error: {unknown} setting(s) could not be read, so this is not a match. GitHub shows them to an administrator of the repository only: sign in to `gh` as one. A token in GH_TOKEN or GITHUB_TOKEN is used in place of that sign-in, and needs the Administration permission"
            ),
        );
    }
    unknown > 0
}

/// The closing line and the exit code for what GitHub says now. `refused` is how many changes `apply --write` could not make, and
/// `None` for `check`, which then says how to turn on what is off.
fn verdict(
    states: &[(Setting, State)],
    refused: Option<usize>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let unknown = complain_unknown(states, err);
    let count = |wanted: fn(&State) -> bool| states.iter().filter(|(_, s)| wanted(s)).count();
    let off = count(|state| *state == State::Off);
    let missing = off + count(|state| matches!(state, State::NotOffered(_)));
    if missing > 0 {
        let how = if off > 0 && refused.is_none() {
            ". `pantheon-scaffold settings apply` lists what it can turn on, and `pantheon-scaffold settings apply --write` does it"
        } else {
            ""
        };
        say(
            err,
            &format!("error: {missing} wanted setting(s) are not on{how}"),
        );
    }
    if unknown || refused.is_some_and(|count| count > 0) {
        FAILED
    } else if missing > 0 {
        DIFFERENT
    } else {
        say(
            out,
            &format!("settings ok: {} wanted setting(s) are on", states.len()),
        );
        MATCH
    }
}

/// `apply` without `--write`: what it would turn on.
fn list(
    states: &[(Setting, State)],
    off: &[Setting],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    for setting in off {
        say(
            out,
            &format!("would turn on {}: {}", setting.option(), setting.effect()),
        );
    }
    if off.is_empty() {
        say(out, "nothing to turn on");
    } else {
        say(
            out,
            &format!(
                "dry run: nothing was changed. Run again with --write to turn on {} setting(s).",
                off.len()
            ),
        );
    }
    if complain_unknown(states, err) {
        FAILED
    } else {
        MATCH
    }
}

/// `apply --write`: turns on each setting that is off, then asks GitHub again.
fn turn_on(
    target: &Target<'_>,
    repository: &Repository,
    wanted: &SecuritySettings,
    before: Vec<(Setting, State)>,
    off: &[Setting],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut refused: Vec<Setting> = Vec::new();
    for setting in off {
        let option = setting.option();
        if *setting == Setting::PushProtection && refused.contains(&Setting::SecretScanning) {
            say(
                err,
                &format!("skipped {option}: it needs secretScanning, which was refused"),
            );
            refused.push(*setting);
            continue;
        }
        let (path, args) = setting.turn_on();
        let why = match target.call(&format!("repos/{}{path}", repository.name), args) {
            Ok(answer) if answer.accepted() => {
                // A 202 is a promise: GitHub makes the change a little later.
                let done = if answer.status == 202 {
                    "accepted"
                } else {
                    "turned on"
                };
                say(out, &format!("{done} {option}"));
                continue;
            }
            Ok(answer) => answer.told(),
            Err(error) => error.to_string(),
        };
        say(err, &format!("refused {option}: {why}"));
        refused.push(*setting);
    }
    if refused.len() == off.len() {
        return verdict(&before, Some(refused.len()), out, err);
    }
    let after = match target.repository() {
        Ok(now) => target.states(&now, wanted),
        Err(message) => {
            say(
                err,
                &format!("error: the settings could not be read again: {message}"),
            );
            return FAILED;
        }
    };
    say(out, "GitHub now says:");
    report(&after, out);
    let waiting = after
        .iter()
        .filter(|(setting, state)| {
            *state == State::Off && off.contains(setting) && !refused.contains(setting)
        })
        .count();
    if waiting > 0 {
        say(
            err,
            &format!(
                "GitHub accepted {waiting} change(s) it does not show yet. Run `pantheon-scaffold settings check` in a minute"
            ),
        );
    }
    verdict(&after, Some(refused.len()), out, err)
}

/// The line that names `settings check` after `init`, `migrate` and an upgrade, for a package that declares the settings. It says
/// nothing about the repository: the upgrade workflow puts it in a pull request.
#[must_use]
pub fn hint(contract: &Contract) -> Option<&'static str> {
    contract.security_settings.as_ref().map(|_| {
        "Security settings: run `pantheon-scaffold settings check` on your own machine to compare the repository's GitHub security settings with the ones it asks for (docs/adopting.md)."
    })
}
