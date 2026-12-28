//! `options.securitySettings`: the GitHub security settings a repository asks for (#1000). The package only declares them in the
//! contract, which `pantheon-scaffold settings` reads; it renders no file for them, because a workflow's log would publish which
//! protection a public repository lacks.

use scaffold_package_tests::pkg::{eval, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};

/// Evaluates a config with every standard file, whose `options` body is `options`, beside a Preset over the settings.
fn render(options: &str) -> Result<Value, String> {
    let root = root();
    let root = root.to_string_lossy();
    let dir = temp_dir();
    std::fs::write(
        dir.path().join("preset.pkl"),
        format!(
            "import \"file://{root}/pkl/Config.pkl\"\n\
             function apply(base: Config.SecuritySettings): Config.SecuritySettings = (base) {{ privateVulnerabilityReporting = false }}\n"
        ),
    )
    .unwrap();
    let config = dir.path().join("scaffold.pkl");
    std::fs::write(
        &config,
        format!(
            "amends \"file://{root}/pkl/Config.pkl\"\n\
             import \"file://{root}/pkl/Config.pkl\"\n\
             import \"file://{root}/pkl/Builtins.pkl\"\n\
             import \"preset.pkl\"\n\
             options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
             workflows {{ ...Builtins.standardWorkflows(options) }}\n\
             files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n"
        ),
    )
    .unwrap();
    eval(&config)
}

fn settings(options: &str) -> Value {
    render(options).unwrap()["securitySettings"].clone()
}

#[test]
fn a_config_that_sets_nothing_asks_for_all_four() {
    assert_eq!(
        settings(""),
        json!({
            "privateVulnerabilityReporting": true,
            "secretScanning": true,
            "secretScanningPushProtection": true,
            "dependabotAlerts": true
        })
    );
}

#[test]
fn a_repository_can_leave_out_each_setting_on_its_own() {
    for name in [
        "privateVulnerabilityReporting",
        "secretScanningPushProtection",
        "dependabotAlerts",
    ] {
        let mut expected = settings("");
        expected[name] = json!(false);
        assert_eq!(
            settings(&format!("securitySettings {{ {name} = false }}")),
            expected,
            "{name}"
        );
    }
}

#[test]
fn a_repository_can_leave_out_secret_scanning_with_push_protection() {
    let found = settings(
        "securitySettings { secretScanning = false; secretScanningPushProtection = false }",
    );
    assert_eq!(found["secretScanning"], json!(false));
    assert_eq!(found["secretScanningPushProtection"], json!(false));
    assert_eq!(found["dependabotAlerts"], json!(true));
}

#[test]
fn push_protection_without_secret_scanning_is_an_error_that_names_both() {
    let error = render("securitySettings { secretScanning = false }").unwrap_err();
    assert!(
        error.contains("options.securitySettings.secretScanningPushProtection")
            && error.contains("options.securitySettings.secretScanning "),
        "{error}"
    );
}

#[test]
fn a_preset_can_change_a_setting_and_the_repository_can_too() {
    let found = settings(
        "securitySettings = preset.apply(new Config.SecuritySettings { dependabotAlerts = false })",
    );
    assert_eq!(
        found,
        json!({
            "privateVulnerabilityReporting": false,
            "secretScanning": true,
            "secretScanningPushProtection": true,
            "dependabotAlerts": false
        })
    );
}

/// The log of a workflow on a public repository is public, so no file the package renders may read or change a setting.
#[test]
fn no_rendered_file_reads_or_changes_a_setting() {
    let contract = render("telemetry = true; rulesets = true").unwrap();
    let files = contract["files"].as_array().unwrap();
    assert!(files.len() > 10, "the standard files are rendered");
    for file in files {
        let text = file["content"].as_str().unwrap_or_default().to_owned()
            + file["template"].as_str().unwrap_or_default();
        for needle in [
            "settings check",
            "settings apply",
            "security_and_analysis",
            "vulnerability-alerts",
            "private-vulnerability-reporting",
        ] {
            assert!(!text.contains(needle), "{}: {needle}", file["path"]);
        }
    }
}
