//! The runner half of the opt-in `telemetry` Builtin (#551, ADR-0045): what an owner is told before anything is sent, the warning
//! when an opted-in repository's report cannot go, and the notice to a repository that never answered. The report itself is built
//! by the Builtin's script, which the runner runs, so there is one payload and not two.

use crate::contract::Contract;
use crate::equality::parse_yaml;
use crate::workflow_path;

/// The workflow that sends the report.
pub const WORKFLOW: &str = workflow_path!("repo-telemetry.yml");

/// The script that builds the report. The contract holds it when `options.telemetry` is on.
pub const SCRIPT: &str = ".github/scripts/send-adoption-report.sh";

/// The script this runner carries, for a repository that has not turned the option on and so has no rendered copy.
pub const EMBEDDED_SCRIPT: &str =
    include_str!("../../../pkl/Builtins/telemetry/assets/send-adoption-report.sh");

/// What is said before the question, and by `telemetry` without `--print`.
pub const DISCLOSURE: &str = "telemetry, when on, sends pantheon-scaffold one small report on a push to main that changes the config, and weekly:
  the repository name, the package and runner versions, the ecosystem, the option values, the Builtin and Preset names,
  the count of drifted files and whether `check` passes. No file contents, secrets, commits or authors.
  The job holds no secret. `pantheon-scaffold telemetry --print` shows the exact report and sends nothing.";

/// Whether a typed answer says yes. Anything else, and nothing, is no.
#[must_use]
pub fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// The warnings for a repository that opted in and whose report cannot be sent: no workflow to send it, or a job that cannot ask
/// GitHub for the OIDC token. The script is rendered exactly when the option is on, so it stands for the option.
#[must_use]
pub fn warnings(contract: &Contract) -> Vec<String> {
    if !contract.files.iter().any(|f| f.path == SCRIPT) {
        return Vec::new();
    }
    let Some(workflow) = contract.files.iter().find(|f| f.path == WORKFLOW) else {
        return vec![format!(
            "options.telemetry is true but {WORKFLOW} is not rendered, so no report is sent. Fix: render `workflows {{ ...Builtins.standardWorkflows(options) }}` in the config, or set `telemetry = false`"
        )];
    };
    if can_request_token(workflow.content.as_deref().unwrap_or_default()) {
        return Vec::new();
    }
    vec![format!(
        "options.telemetry is true but the report job in {WORKFLOW} has no `id-token: write`, so the report cannot be sent. Fix: give the `report` job `permissions: id-token: write` in the Preset that changes it, or set `telemetry = false`"
    )]
}

/// The job's permissions replace the workflow's, so the workflow's count only for a job that names none. A workflow that does
/// not read as YAML is not this warning's to report.
fn can_request_token(text: &str) -> bool {
    let Ok(doc) = parse_yaml(text) else {
        return true;
    };
    let job = &doc["jobs"]["report"]["permissions"];
    let permissions = if job.is_null() {
        &doc["permissions"]
    } else {
        job
    };
    permissions == "write-all" || permissions["id-token"] == "write"
}

/// The line `upgrade` prints for a config that never says `telemetry`, so an owner hears the option exists. An answer of either
/// kind, `true` or `false`, silences it.
#[must_use]
pub fn upgrade_notice(config: &str) -> Option<String> {
    let answered = config.lines().any(|line| {
        line.trim_start()
            .strip_prefix("telemetry")
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    });
    (!answered).then(|| {
        "note: this repository has not said whether to report its adoption to pantheon-scaffold. Read what is sent with `pantheon-scaffold telemetry`, then set `telemetry = true` or `telemetry = false` in options (docs/adopting.md)".to_owned()
    })
}

/// `owner/name` from the address of a GitHub remote, or `None` for any other address.
#[must_use]
pub fn repository_of(remote: &str) -> Option<String> {
    let remote = remote.trim().trim_end_matches('/');
    let path = [
        "https://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
    ]
    .iter()
    .find_map(|prefix| remote.strip_prefix(prefix))?;
    let path = path.strip_suffix(".git").unwrap_or(path);
    match path.split_once('/') {
        Some((owner, name)) if !owner.is_empty() && !name.is_empty() && !name.contains('/') => {
            Some(path.to_owned())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::parse_contract;
    use serde_json::json;

    fn contract(files: &[(&str, &str)]) -> Contract {
        let files: Vec<_> = files
            .iter()
            .map(|(path, content)| json!({"path": path, "class": "owned", "mode": "0644", "content": content}))
            .collect();
        parse_contract(&json!({
            "schemaVersion": 4, "files": files, "pins": [],
            "escapeHatch": {"uses": 0, "constructs": 0}
        }))
        .expect("a valid contract")
    }

    fn with_workflow(text: &str) -> Vec<String> {
        warnings(&contract(&[(SCRIPT, "x"), (WORKFLOW, text)]))
    }

    #[test]
    fn a_repository_that_did_not_opt_in_is_not_warned() {
        assert!(warnings(&contract(&[(WORKFLOW, "jobs: {}\n")])).is_empty());
    }

    #[test]
    fn a_job_that_can_ask_for_the_token_is_not_warned() {
        for text in [
            "jobs:\n  report:\n    permissions:\n      id-token: write\n",
            "permissions:\n  id-token: write\njobs:\n  report: {}\n",
            "permissions: write-all\njobs:\n  report: {}\n",
            ": not yaml: [\n",
        ] {
            assert!(with_workflow(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_job_that_cannot_ask_for_the_token_is_warned() {
        for text in [
            "jobs:\n  report:\n    permissions:\n      contents: read\n",
            "permissions:\n  id-token: write\njobs:\n  report:\n    permissions:\n      contents: read\n",
            "jobs:\n  report:\n    permissions:\n      id-token: read\n",
            "jobs:\n  report: {}\n",
        ] {
            let found = with_workflow(text);
            assert_eq!(found.len(), 1, "{text}");
            assert!(found[0].contains("`id-token: write`"), "{found:?}");
        }
    }

    #[test]
    fn an_opted_in_repository_with_no_workflow_is_warned() {
        let found = warnings(&contract(&[(SCRIPT, "x")]));
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("is not rendered"), "{found:?}");
    }

    #[test]
    fn only_yes_is_yes() {
        for answer in ["y\n", " YES ", "yes"] {
            assert!(is_yes(answer), "{answer:?}");
        }
        for answer in ["", "\n", "n", "no", "yess", "sure"] {
            assert!(!is_yes(answer), "{answer:?}");
        }
    }

    #[test]
    fn a_config_that_never_answered_gets_the_notice_and_either_answer_silences_it() {
        for text in [
            "options {\n}\n",
            "  // telemetry = true\n",
            "telemetryX = 1\n",
        ] {
            assert!(upgrade_notice(text).is_some(), "{text}");
        }
        for text in ["  telemetry = true\n", "telemetry=false\n"] {
            assert_eq!(upgrade_notice(text), None, "{text}");
        }
    }

    #[test]
    fn a_github_remote_names_its_repository() {
        for remote in [
            "https://github.com/o/r",
            "https://github.com/o/r.git\n",
            "git@github.com:o/r.git",
            "ssh://git@github.com/o/r/",
        ] {
            assert_eq!(repository_of(remote).as_deref(), Some("o/r"), "{remote}");
        }
        for remote in [
            "https://gitlab.com/o/r",
            "https://github.com/o",
            "https://github.com/o/r/x",
            "https://github.com//r",
            "git@github.com:o/",
        ] {
            assert_eq!(repository_of(remote), None, "{remote}");
        }
    }
}
