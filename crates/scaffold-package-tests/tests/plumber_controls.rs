//! The Plumber controls `.plumber.yaml` turns on beyond the ported tekhne set (#704). The file has no `extends`, so Plumber skips any
//! control it does not list. `containerImageMustNotUseForbiddenTags` (ISSUE-102, Medium) and `pipelineMustNotUseDockerInDocker`
//! (ISSUE-412 and ISSUE-413, High) are listed for every repository: neither blocks under the default Critical-only gate.
//! `securityJobsMustNotBeWeakened` (ISSUE-410, Critical) blocks a pull request, so it is listed only with `options.plumberSecurityJobs`.
//! pkl/Builtins/plumber/tests/plumber-security-jobs.feature shows the option's error through the runner.

use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{content, eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

const TYPESCRIPT: &str = "ecosystem = \"typescript\"; runnerVersion = \"0.4.0\";";
const RUST: &str = "ecosystem = \"rust\"; toolchain = \"1.96.1\"; runnerVersion = \"0.4.0\"; skills = false; binary = false;";

fn try_render(options: &str) -> Result<Value, String> {
    let dir = temp_dir();
    let path = dir.path().join("plumber-controls.pkl");
    let config = format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options) }}\n",
        root = root().to_string_lossy()
    );
    std::fs::write(&path, config).unwrap();
    eval(&path)
}

/// The `github.controls` mapping of the rendered `.plumber.yaml`.
fn controls(options: &str) -> Value {
    let contract = try_render(options).unwrap_or_else(|e| panic!("{options}: {e}"));
    let config =
        parse_yaml(content(&contract, ".scaffold/plumber.yaml")).expect(".plumber.yaml parses");
    config["github"]["controls"].clone()
}

fn forbidden_tags() -> Value {
    json!({
        "enabled": true,
        "tags": ["latest", "dev", "development", "staging", "main", "master"],
        "containerImagesMustBePinnedByDigest": false
    })
}

fn docker_in_docker() -> Value {
    json!({ "enabled": true, "detectInsecureDaemon": true })
}

fn security_jobs() -> Value {
    json!({
        "enabled": true,
        "securityJobPatterns": [
            "*codeql*", "*dependency-review*", "*trufflehog*", "*gitleaks*", "*osv-scanner*", "*-sast", "*-sast-*",
            "*-scan", "*scan*", "*-security", "*-security-*", "*-audit", "*-audit-*"
        ],
        "allowFailureMustBeFalse": { "enabled": true },
        "rulesMustNotBeRedefined": { "enabled": true },
        "whenMustNotBeManual": { "enabled": true }
    })
}

#[test]
fn every_repository_gets_the_forbidden_tags_and_docker_in_docker_controls_and_not_the_security_jobs_one()
 {
    for ecosystem in [TYPESCRIPT, RUST] {
        let found = controls(ecosystem);
        assert_eq!(
            found["containerImageMustNotUseForbiddenTags"],
            forbidden_tags(),
            "{ecosystem}"
        );
        assert_eq!(
            found["pipelineMustNotUseDockerInDocker"],
            docker_in_docker(),
            "{ecosystem}"
        );
        assert_eq!(
            found["securityJobsMustNotBeWeakened"],
            Value::Null,
            "{ecosystem}"
        );
    }
}

#[test]
fn plumber_security_jobs_adds_the_security_jobs_control_and_keeps_the_other_two() {
    for ecosystem in [TYPESCRIPT, RUST] {
        let found = controls(&format!("{ecosystem} plumberSecurityJobs = true"));
        assert_eq!(
            found["securityJobsMustNotBeWeakened"],
            security_jobs(),
            "{ecosystem}"
        );
        assert_eq!(
            found["containerImageMustNotUseForbiddenTags"],
            forbidden_tags()
        );
        assert_eq!(
            found["pipelineMustNotUseDockerInDocker"],
            docker_in_docker()
        );
    }
}

#[test]
fn plumber_security_jobs_and_the_score_gate_apply_together() {
    let found = controls(&format!(
        "{TYPESCRIPT} plumberSecurityJobs = true; plumberMinPoints = 90"
    ));
    assert_eq!(found["securityJobsMustNotBeWeakened"], security_jobs());
}

#[test]
fn plumber_security_jobs_with_plumber_left_out_is_an_error_naming_the_option() {
    let error = try_render(&format!(
        "{TYPESCRIPT} plumberSecurityJobs = true; without {{ \"plumber\" }}"
    ))
    .expect_err("the option needs the plumber builtin");
    assert!(error.contains("options.plumberSecurityJobs"), "{error}");
    assert!(error.contains("\"plumber\""), "{error}");
}

#[test]
fn plumber_security_jobs_off_with_plumber_left_out_is_fine() {
    try_render(&format!(
        "{TYPESCRIPT} plumberSecurityJobs = false; without {{ \"plumber\" }}"
    ))
    .expect("an option left at its default needs nothing");
}
