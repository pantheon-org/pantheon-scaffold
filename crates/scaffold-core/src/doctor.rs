//! `doctor`: whether a `scaffold.pkl` is valid and consistent, without rendering it (docs/doctor.md). The one read of the disk is the list
//! of tracked cache folders the `no-cache-files` check would fail on, which the command passes in as `warnings`: they do not change the
//! verdict.
//!
//! The command makes three independent reads of the config (its options, which builtins are present, and the contract) and this
//! module turns what they returned into one report. It has no rule of its own: a problem is the text pkl threw, which is the
//! package's own message, so the two cannot drift.

use crate::contract::{Contract, FileClass};
use serde::Serialize;
use serde_json::{Map, Value};

/// The builtins an option switches (`options.markdownlint` turns `markdownlint` on and `rumdl` off, `options.biome` turns `biome` on):
/// absent without being in `without`, they are left out by an option, not by the ecosystem.
const OPT_IN: [&str; 3] = ["biome", "markdownlint", "rumdl"];

/// The options the report shows, in the order it shows them. `doctor.options` in `pkl/Config.pkl` supplies them.
const SHOWN: [&str; 10] = [
    "ecosystem",
    "toolchain",
    "skills",
    "binary",
    "features",
    "releaseShape",
    "reviewBot",
    "crateName",
    "skillName",
    "versionFile",
];

/// What the three reads returned. The message of an `Err` is pkl's own error text.
#[derive(Debug)]
pub struct Inputs {
    pub options: Result<Value, Box<dyn std::error::Error>>,
    pub builtins: Result<Value, Box<dyn std::error::Error>>,
    pub contract: Result<Contract, Box<dyn std::error::Error>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeftOut {
    pub name: String,
    /// `without` when `options.without` names it, `ecosystem` when the ecosystem leaves it out.
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    pub path: String,
    pub class: FileClass,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// `true` valid, `false` not valid, absent (`null`) when the report could not be made: the config renders, but this
    /// package has no members for the hidden `doctor` reads, which is a runner newer than the package.
    pub valid: Option<bool>,
    pub config: String,
    /// The runner that made the report.
    pub runner: String,
    /// Where the package was loaded from. Absent for a local package.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// The version the package URI names, so a reader does not have to parse the URI to learn which pair it read. Absent for
    /// a local package, and for a URI that names no version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_version: Option<String>,
    /// The oldest runner the package renders with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_runner: Option<String>,
    /// The options with their defaults made explicit. Absent when they could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Map<String, Value>>,
    pub left_out: Vec<LeftOut>,
    pub files: Vec<FileEntry>,
    pub pins: usize,
    pub presets: Vec<String>,
    pub problems: Vec<String>,
    /// What the repository would fail on once rendered, and how to fix it, such as a tracked cache folder (`cache_folders`). The caller
    /// fills it in; a warning never changes `valid`.
    pub warnings: Vec<String>,
}

/// Builds the report. Only the first failing read is a problem: the options are read by the builtins and the builtins by the
/// contract, so a later read fails with the same cause and naming it again would only repeat it.
pub fn build(config: &str, runner: &str, inputs: Inputs) -> Report {
    let mut report = Report {
        valid: Some(true),
        config: config.to_owned(),
        runner: runner.to_owned(),
        package: None,
        package_version: None,
        requires_runner: None,
        options: None,
        left_out: Vec::new(),
        files: Vec::new(),
        pins: 0,
        presets: Vec::new(),
        problems: Vec::new(),
        warnings: Vec::new(),
    };
    let without = match &inputs.options {
        Ok(Value::Object(options)) => {
            report.options = Some(options.clone());
            names(options.get("without"))
        }
        Ok(_) => {
            report
                .problems
                .push("the options did not read as an object".to_owned());
            Vec::new()
        }
        Err(problem) => {
            report.problems.push(problem.to_string());
            Vec::new()
        }
    };
    match &inputs.builtins {
        Ok(Value::Object(flags)) => {
            // By name, so the report does not depend on the order pkl listed the builtins in.
            let mut sorted: Vec<_> = flags.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(b.0));
            report.left_out = sorted
                .into_iter()
                .filter(|(_, present)| present.as_bool() == Some(false))
                .map(|(name, _)| LeftOut {
                    name: name.clone(),
                    reason: if without.contains(name) {
                        "without"
                    } else if OPT_IN.contains(&name.as_str()) {
                        "option"
                    } else {
                        "ecosystem"
                    },
                })
                .collect();
        }
        Ok(_) => {}
        Err(problem) => {
            if report.problems.is_empty() {
                report.problems.push(problem.to_string());
            }
        }
    }
    let mut contract_read = false;
    match inputs.contract {
        Ok(contract) => {
            contract_read = true;
            report.package = contract.package_uri;
            report.package_version = report
                .package
                .as_deref()
                .and_then(version_from_package_uri)
                .map(str::to_owned);
            report.requires_runner = contract.requires.map(|r| r.runner);
            report.pins = contract.pins.len();
            report.presets = contract.presets.unwrap_or_default();
            report.files = contract
                .files
                .into_iter()
                .map(|f| FileEntry {
                    path: f.path,
                    class: f.class,
                })
                .collect();
        }
        Err(problem) => {
            if report.problems.is_empty() {
                report.problems.push(problem.to_string());
            }
        }
    }
    // The contract is what render and check read. When it parses, the config is not broken, so a problem left is the package
    // lacking a member this runner reads, and the verdict is unknown rather than false.
    report.valid = if report.problems.is_empty() {
        Some(true)
    } else if contract_read
        && report
            .problems
            .iter()
            .any(|problem| predates_the_doctor_reads(problem))
    {
        None
    } else {
        Some(false)
    };
    report
}

/// The version a package URI names: the segment between `@` and `::`, as in
/// `…/pantheon-scaffold@0.4.2::sha256:…`. A local package has no URI, and an older URI may name no version.
pub(crate) fn version_from_package_uri(uri: &str) -> Option<&str> {
    let (_, after_at) = uri.rsplit_once('@')?;
    let version = after_at.split("::").next()?;
    if version.is_empty() {
        None
    } else {
        Some(version)
    }
}

/// pkl's answer when the package has no `doctor` member: the hidden reads this runner makes postdate it.
fn predates_the_doctor_reads(problem: &str) -> bool {
    problem.contains("Cannot find property `doctor`")
}

fn names(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The message of a pkl error, without its stack: the lines after the `Pkl Error` banner up to the first blank line. Text that is
/// not a pkl error, or has no banner, is kept whole. `--json` keeps the full pkl output.
fn headline(problem: &str) -> String {
    let body = problem
        .split_once("–– Pkl Error ––\n")
        .map_or(problem, |(_, rest)| rest);
    body.split("\n\n").next().unwrap_or(body).trim().to_owned()
}

fn shown(value: &Value) -> String {
    match value {
        Value::Null => "not set".to_owned(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn class_count(files: &[FileEntry], class: FileClass) -> usize {
    files.iter().filter(|f| f.class == class).count()
}

/// The text report: a few short lines, with counts instead of the file list (`--json` has the list).
pub fn render_text(report: &Report) -> String {
    let mut lines = Vec::new();
    match report.valid {
        Some(true) => lines.push(format!("doctor ok: {}", report.config)),
        Some(false) => {
            let count = report.problems.len();
            let head = if count == 1 {
                "doctor found a problem".to_owned()
            } else {
                format!("doctor found {count} problems")
            };
            lines.push(format!("{head}: {}", report.config));
        }
        None => {
            lines.push(format!("doctor could not say: {}", report.config));
            lines.push(
                "  the config renders, so it is not broken: this package has no members for doctor to read, which is what a runner newer than the package looks like. Upgrade the package, or run the runner of its release."
                    .to_owned(),
            );
        }
    }
    if report.valid != Some(true) {
        for problem in &report.problems {
            lines.push(format!(
                "  problem: {}",
                headline(problem).replace('\n', "\n    ")
            ));
        }
    }
    for warning in &report.warnings {
        lines.push(format!("  warning: {warning}"));
    }
    if let Some(package) = &report.package {
        lines.push(format!("  package: {package}"));
    }
    match &report.requires_runner {
        Some(need) => lines.push(format!(
            "  runner: {} (the package needs {need} or newer)",
            report.runner
        )),
        None => lines.push(format!("  runner: {}", report.runner)),
    }
    if let Some(options) = &report.options {
        lines.push("  options:".to_owned());
        for key in SHOWN {
            if let Some(value) = options.get(key) {
                lines.push(format!("    {key}: {}", shown(value)));
            }
        }
    }
    if report.valid == Some(true) || !report.left_out.is_empty() {
        let left_out = if report.left_out.is_empty() {
            "none".to_owned()
        } else {
            report
                .left_out
                .iter()
                .map(|l| format!("{} ({})", l.name, l.reason))
                .collect::<Vec<_>>()
                .join(", ")
        };
        lines.push(format!("  left out: {left_out}"));
    }
    if report.valid != Some(false) {
        lines.push(format!(
            "  would render: {} files (owned {}, seed {}, external {}), {} pins, {} presets",
            report.files.len(),
            class_count(&report.files, FileClass::Owned),
            class_count(&report.files, FileClass::Seed),
            class_count(&report.files, FileClass::External),
            report.pins,
            report.presets.len()
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{ContractFile, EscapeHatch, Mode, Pin, Requires};
    use serde_json::json;

    fn file(path: &str, class: FileClass) -> ContractFile {
        ContractFile {
            path: path.to_owned(),
            class,
            mode: Mode::Regular,
            content: Some(String::new()),
            template: None,
            context: None,
            remove_on_detach: None,
            builtins: Vec::new(),
            replaced_jobs: Vec::new(),
            added_jobs: Vec::new(),
            removed_jobs: Vec::new(),
        }
    }

    fn contract() -> Contract {
        Contract {
            schema_version: 2,
            files: vec![
                file("a.yml", FileClass::Owned),
                file("b.yml", FileClass::Owned),
                file("c.md", FileClass::Seed),
            ],
            pins: vec![Pin {
                action: "actions/checkout".to_owned(),
                sha: "0".repeat(40),
                version: "v4".to_owned(),
            }],
            escape_hatch: EscapeHatch {
                uses: 0,
                constructs: 1,
            },
            package_uri: Some("package://example.invalid/pkg@0.4.2".to_owned()),
            requires: Some(Requires {
                runner: "0.4.0".to_owned(),
            }),
            security_builtins: None,
            builtin_tools: None,
            duplicate_ignore: None,
            local_files: None,
            presets: Some(vec!["presets/x.pkl".to_owned()]),
            deprecations: None,
            moves: None,
            renamed_workflows: None,
            security_settings: None,
        }
    }

    fn options() -> Value {
        json!({
            "ecosystem": "rust", "toolchain": "1.96.1", "skills": false, "binary": false,
            "features": "default", "releaseShape": "published", "reviewBot": "auto",
            "crateName": null, "skillName": null, "versionFile": null,
            "without": ["plumber"]
        })
    }

    fn builtins() -> Value {
        json!({"plumber": false, "cargo-deny": false, "rust-ci": true})
    }

    fn valid() -> Inputs {
        Inputs {
            options: Ok(options()),
            builtins: Ok(builtins()),
            contract: Ok(contract()),
        }
    }

    #[test]
    fn a_valid_config_has_no_problem() {
        let report = build("scaffold.pkl", "0.5.0", valid());
        assert_eq!(report.valid, Some(true));
        assert!(report.problems.is_empty());
        assert_eq!(report.files.len(), 3);
        assert_eq!(report.pins, 1);
        assert_eq!(
            report.package.as_deref(),
            Some("package://example.invalid/pkg@0.4.2")
        );
        assert_eq!(report.requires_runner.as_deref(), Some("0.4.0"));
    }

    #[test]
    fn a_left_out_builtin_says_why() {
        let report = build("scaffold.pkl", "0.5.0", valid());
        assert_eq!(
            report.left_out,
            vec![
                LeftOut {
                    name: "cargo-deny".to_owned(),
                    reason: "ecosystem"
                },
                LeftOut {
                    name: "plumber".to_owned(),
                    reason: "without"
                },
            ]
        );
    }

    #[test]
    fn a_builtin_an_option_switches_is_left_out_by_the_option_and_not_by_the_ecosystem() {
        let mut inputs = valid();
        inputs.builtins = Ok(
            json!({"biome": false, "markdownlint": false, "rumdl": false, "plumber": false, "cargo-deny": false}),
        );
        let report = build("scaffold.pkl", "0.5.0", inputs);
        let reasons: Vec<_> = report
            .left_out
            .iter()
            .map(|l| format!("{} {}", l.name, l.reason))
            .collect();
        assert_eq!(
            reasons,
            [
                "biome option",
                "cargo-deny ecosystem",
                "markdownlint option",
                "plumber without",
                "rumdl option"
            ]
        );
    }

    #[test]
    fn the_first_failing_read_is_the_only_problem() {
        let inputs = Inputs {
            options: Ok(options()),
            builtins: Err("options.plumberMinPoints is 101".into()),
            contract: Err("pkl eval failed: options.plumberMinPoints is 101".into()),
        };
        let report = build("scaffold.pkl", "0.5.0", inputs);
        assert_eq!(report.valid, Some(false));
        assert_eq!(
            report.problems,
            vec!["options.plumberMinPoints is 101".to_owned()]
        );
        assert!(report.files.is_empty());
    }

    #[test]
    fn a_contract_only_problem_is_reported_when_the_others_read() {
        let inputs = Inputs {
            options: Ok(options()),
            builtins: Ok(builtins()),
            contract: Err("options.skillName is required".into()),
        };
        let report = build("scaffold.pkl", "0.5.0", inputs);
        assert_eq!(report.valid, Some(false));
        assert_eq!(
            report.problems,
            vec!["options.skillName is required".to_owned()]
        );
    }

    /// A package older than the runner's hidden `doctor` reads has no `doctor` member to evaluate, so `doctor.options` and
    /// `doctor.builtins` fail while the contract still parses. The config renders, so the verdict is unknown, not invalid.
    #[test]
    fn a_package_that_predates_the_doctor_reads_is_unknown_not_invalid() {
        let missing = "pkl eval failed (exit 1):\n–– Pkl Error ––\nCannot find property `doctor`.\n\n1 | new JsonRenderer { omitNullProperties = false }.renderValue(doctor.options)".to_owned();
        let inputs = Inputs {
            options: Err(missing.clone().into()),
            builtins: Err(missing.clone().into()),
            contract: Ok(contract()),
        };
        let report = build("scaffold.pkl", "0.5.0", inputs);
        assert_eq!(report.valid, None);
        assert_eq!(report.files.len(), 3, "the contract still parsed");
        let text = render_text(&report);
        assert!(text.contains("doctor could not say"), "{text}");
        assert!(text.contains("the config renders"), "{text}");
        assert!(!text.contains("doctor found a problem"), "{text}");
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains(r#""valid":null"#), "{json}");
    }

    #[test]
    fn text_names_the_options_the_left_out_and_the_counts() {
        let text = render_text(&build("scaffold.pkl", "0.5.0", valid()));
        assert!(text.starts_with("doctor ok: scaffold.pkl"));
        assert!(text.contains("    ecosystem: rust"));
        assert!(text.contains("    skillName: not set"));
        assert!(text.contains("left out: cargo-deny (ecosystem), plumber (without)"));
        assert!(
            text.contains("would render: 3 files (owned 2, seed 1, external 0), 1 pins, 1 presets")
        );
        assert!(text.contains("runner: 0.5.0 (the package needs 0.4.0 or newer)"));
    }

    #[test]
    fn a_warning_is_shown_and_does_not_change_the_verdict() {
        let mut report = build("scaffold.pkl", "0.5.0", valid());
        assert!(report.warnings.is_empty());
        report.warnings = vec!["target/ is tracked by git".to_owned()];
        assert_eq!(report.valid, Some(true));
        let text = render_text(&report);
        assert!(text.starts_with("doctor ok: scaffold.pkl"), "{text}");
        assert!(
            text.contains("\n  warning: target/ is tracked by git\n"),
            "{text}"
        );
        let json = serde_json::to_string(&report).unwrap();
        assert!(
            json.contains(r#""warnings":["target/ is tracked by git"]"#),
            "{json}"
        );
    }

    #[test]
    fn text_for_a_problem_quotes_it_and_skips_the_counts() {
        let inputs = Inputs {
            options: Ok(options()),
            builtins: Err("first line\nsecond line".into()),
            contract: Err("ignored".into()),
        };
        let text = render_text(&build("scaffold.pkl", "0.5.0", inputs));
        assert!(text.starts_with("doctor found a problem: scaffold.pkl"));
        assert!(text.contains("  problem: first line\n    second line"));
        assert!(!text.contains("would render"));
    }

    #[test]
    fn a_valid_config_that_leaves_nothing_out_says_none() {
        let inputs = Inputs {
            options: Ok(options()),
            builtins: Ok(json!({"plumber": true})),
            contract: Ok(contract()),
        };
        let text = render_text(&build("scaffold.pkl", "0.5.0", inputs));
        assert!(text.contains("left out: none"));
    }

    #[test]
    fn a_problem_still_shows_what_is_left_out_when_something_is() {
        let inputs = Inputs {
            options: Ok(options()),
            builtins: Ok(builtins()),
            contract: Err("options.skillName is required".into()),
        };
        let text = render_text(&build("scaffold.pkl", "0.5.0", inputs));
        assert!(text.contains("left out: cargo-deny (ecosystem), plumber (without)"));
    }

    #[test]
    fn a_problem_with_nothing_left_out_has_no_left_out_line() {
        let inputs = Inputs {
            options: Ok(options()),
            builtins: Ok(json!({"plumber": true})),
            contract: Err("options.skillName is required".into()),
        };
        let text = render_text(&build("scaffold.pkl", "0.5.0", inputs));
        assert!(!text.contains("left out"));
    }

    #[test]
    fn a_pkl_error_is_shown_without_its_stack() {
        let error = "pkl eval failed (exit 1):\n–– Pkl Error ––\noptions.x is 1: use 0.\n\n148 | throw(p)\n    ^^^\nat Presence";
        assert_eq!(headline(error), "options.x is 1: use 0.");
        assert_eq!(headline("no banner here"), "no banner here");
    }

    #[test]
    fn json_carries_every_file_and_the_reason() {
        let report = build("scaffold.pkl", "0.5.0", valid());
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains(r#""valid":true"#));
        assert!(json.contains(r#""path":"a.yml","class":"owned""#));
        assert!(json.contains(r#""name":"plumber","reason":"without""#));
        assert!(json.contains(r#""packageVersion":"0.4.2""#));
        assert!(json.contains(r#""requiresRunner":"0.4.0""#));
    }

    #[test]
    fn a_local_package_names_no_version() {
        let mut local = contract();
        local.package_uri = None;
        let inputs = Inputs {
            options: Ok(options()),
            builtins: Ok(builtins()),
            contract: Ok(local),
        };
        let report = build("scaffold.pkl", "0.5.0", inputs);
        assert_eq!(report.package, None);
        assert_eq!(report.package_version, None);
        assert!(
            !serde_json::to_string(&report)
                .unwrap()
                .contains("packageVersion")
        );
    }

    #[test]
    fn options_that_are_not_an_object_are_a_problem() {
        let inputs = Inputs {
            options: Ok(json!([])),
            builtins: Ok(builtins()),
            contract: Ok(contract()),
        };
        let report = build("scaffold.pkl", "0.5.0", inputs);
        assert_eq!(report.valid, Some(false));
    }
}
