//! Plain-language account of how a drifted file differs from the Builtin's file, for the person onboarding a repository. Each
//! line of [`explain`] says what the repository has, what the scaffold's file has, and so what an overwrite would change;
//! [`additions`] keeps only what the repository's file has beyond the scaffold's, which is what a file kept as a Preset carries.
//! Both come from one walk of the two files. YAML files are compared by value, so quoting, comments and layout never show; any
//! other file is compared by line, ignoring blank lines.

use serde_json::Value;

use crate::equality::parse_yaml;

/// The most changes [`explain`] names for one file; the rest are counted. [`additions`] is never cut.
const MAX_LINES: usize = 8;
/// The longest value or line shown, in characters.
const MAX_SHOWN: usize = 60;
/// The mark on an addition that changes nothing, because its group is switched off in the repository's file.
const INERT: &str = " (inert: enabled is false)";

/// One place where the two files differ: the value at `path` in each, `None` where a file does not set it.
#[derive(Debug)]
struct Change<'a> {
    path: String,
    scaffold: Option<&'a Value>,
    yours: Option<&'a Value>,
    /// Under a group of the repository's file whose `enabled` is false, so the setting changes nothing.
    inert: bool,
}

impl Change<'_> {
    fn name(&self) -> String {
        if self.path.is_empty() {
            "the file".to_owned()
        } else {
            format!("`{}`", self.path)
        }
    }
}

/// Both files parsed, when `yaml` is set and both parse; `None` means compare by line.
fn parse_both(yaml: bool, rendered: &str, on_disk: &str) -> Option<(Value, Value)> {
    if !yaml {
        return None;
    }
    parse_yaml(rendered)
        .and_then(|a| parse_yaml(on_disk).map(|b| (a, b)))
        .ok()
}

/// What is different between `rendered` (the scaffold's file) and `on_disk` (the repository's file), one sentence each. `yaml` selects
/// the by-value comparison; a file that does not parse as YAML falls back to the line comparison.
pub fn explain(yaml: bool, rendered: &str, on_disk: &str) -> Vec<String> {
    let lines = match parse_both(yaml, rendered, on_disk) {
        Some((scaffold, yours)) => changes(&scaffold, &yours)
            .iter()
            .filter_map(sentence)
            .collect(),
        None => text_lines(rendered, on_disk),
    };
    capped(lines)
}

/// What `on_disk` (the repository's file) has beyond `rendered` (the scaffold's file), one line each: a setting only it has, a value
/// it sets differently, or an item only its list holds; for a file that is not YAML, a line only it has, comments left out. What only
/// the scaffold's file sets is left out. A setting under a group whose `enabled` is false is marked inert. Every addition is named.
pub fn additions(yaml: bool, rendered: &str, on_disk: &str) -> Vec<String> {
    match parse_both(yaml, rendered, on_disk) {
        Some((scaffold, yours)) => {
            let mut out = Vec::new();
            for change in changes(&scaffold, &yours) {
                added(&change, &mut out);
            }
            out
        }
        None => added_lines(rendered, on_disk),
    }
}

fn capped(mut lines: Vec<String>) -> Vec<String> {
    if lines.len() > MAX_LINES {
        let more = lines.len() - MAX_LINES;
        lines.truncate(MAX_LINES);
        lines.push(format!("and {more} more difference(s)"));
    }
    lines
}

fn shorten(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= MAX_SHOWN {
        flat
    } else {
        let head: String = flat.chars().take(MAX_SHOWN).collect();
        format!("{head}...")
    }
}

fn describe(value: &Value) -> String {
    match value {
        Value::String(s) => format!("\"{}\"", shorten(s)),
        Value::Array(items) => format!("a list of {}", count(items.len(), "item")),
        Value::Object(map) => format!("a group of {}", count(map.len(), "setting")),
        other => other.to_string(),
    }
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// A group switched off: an object whose `enabled` is false.
fn disabled(value: &Value) -> bool {
    value.get("enabled") == Some(&Value::Bool(false))
}

/// Every place the two files differ, scaffold keys first, in a stable order.
fn changes<'a>(scaffold: &'a Value, yours: &'a Value) -> Vec<Change<'a>> {
    let mut out = Vec::new();
    walk(Some(scaffold), Some(yours), "", false, &mut out);
    out
}

fn walk<'a>(
    scaffold: Option<&'a Value>,
    yours: Option<&'a Value>,
    path: &str,
    inert: bool,
    out: &mut Vec<Change<'a>>,
) {
    if scaffold == yours {
        return;
    }
    let (Some(Value::Object(a)), Some(Value::Object(b))) = (scaffold, yours) else {
        out.push(Change {
            path: path.to_owned(),
            scaffold,
            yours,
            inert,
        });
        return;
    };
    let switched_off = yours.is_some_and(disabled);
    let mut keys: Vec<&String> = a.keys().collect();
    keys.extend(b.keys().filter(|k| !a.contains_key(*k)));
    for key in keys {
        let next = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        // The switch itself is never inert: turning a check off is the change.
        let inert = inert || (switched_off && key != "enabled");
        walk(a.get(key), b.get(key), &next, inert, out);
    }
}

/// The [`explain`] sentence for one change.
fn sentence(change: &Change) -> Option<String> {
    let name = change.name();
    match (change.scaffold, change.yours) {
        (Some(a), None) => Some(format!(
            "the scaffold sets {name} to {}; yours does not set it",
            describe(a)
        )),
        (None, Some(b)) => Some(format!(
            "yours sets {name} to {}; the scaffold does not set it, so an overwrite removes it",
            describe(b)
        )),
        (Some(a), Some(b)) => Some(format!(
            "{name} is {} in yours and {} in the scaffold's",
            describe(b),
            describe(a)
        )),
        (None, None) => None,
    }
}

/// The [`additions`] lines for one change: nothing when only the scaffold sets it.
fn added(change: &Change, out: &mut Vec<String>) {
    let name = change.name();
    let mark = if change.inert { INERT } else { "" };
    match (change.scaffold, change.yours) {
        (_, None) => {}
        (None, Some(b)) => {
            let mark = if change.inert || disabled(b) {
                INERT
            } else {
                ""
            };
            out.push(format!("{name} = {}{mark}", summary(b)));
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            let (groups, items): (Vec<&Value>, Vec<&Value>) = b
                .iter()
                .filter(|item| !a.contains(item))
                .partition(|item| item.is_object() || item.is_array());
            for item in items {
                out.push(format!("{name} gains {}{mark}", describe(item)));
            }
            if !groups.is_empty() {
                out.push(format!(
                    "{name} gains {} the scaffold's list does not have{mark}",
                    count(groups.len(), "group")
                ));
            }
        }
        (Some(a), Some(b)) => out.push(format!(
            "{name} = {} (the scaffold's: {}){mark}",
            describe(b),
            describe(a)
        )),
    }
}

/// A value only the repository's file sets, in one line: a group names its settings, a list of plain values names them.
fn summary(value: &Value) -> String {
    match value {
        Value::Object(map) if map.is_empty() => "an empty group".to_owned(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| match value {
                Value::Array(items) => format!("{key} ({})", count(items.len(), "item")),
                Value::Object(inner) => format!("{key} ({})", count(inner.len(), "setting")),
                _ => key.clone(),
            })
            .collect::<Vec<_>>()
            .join(", "),
        Value::Array(items) if items.is_empty() => "an empty list".to_owned(),
        Value::Array(items) if items.iter().all(|i| !i.is_object() && !i.is_array()) => {
            items.iter().map(describe).collect::<Vec<_>>().join(", ")
        }
        other => describe(other),
    }
}

/// The lines only `on_disk` has, for a file compared by line. A comment line (`#`) is not a setting, so it is left out.
fn added_lines(rendered: &str, on_disk: &str) -> Vec<String> {
    let scaffold: Vec<&str> = rendered.lines().map(str::trim).collect();
    on_disk
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !scaffold.contains(l))
        .map(|l| format!("the line `{}`", shorten(l)))
        .collect()
}

fn text_lines(rendered: &str, on_disk: &str) -> Vec<String> {
    let keep = |text: &'_ str| -> Vec<String> {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (scaffold, yours) = (keep(rendered), keep(on_disk));
    let mut out = Vec::new();
    for line in yours.iter().filter(|l| !scaffold.contains(l)) {
        out.push(format!(
            "yours has the line `{}`, which the scaffold's file does not; an overwrite removes it",
            shorten(line)
        ));
    }
    for line in scaffold.iter().filter(|l| !yours.contains(l)) {
        out.push(format!(
            "the scaffold's file has the line `{}`, which yours does not",
            shorten(line)
        ));
    }
    if out.is_empty() {
        out.push("the same lines in a different order or spacing".to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_set_in_both_files_names_both_values() {
        let out = explain(
            true,
            "jobs:\n  p:\n    timeout-minutes: 5\n",
            "jobs:\n  p:\n    timeout-minutes: 30\n",
        );
        assert_eq!(
            out,
            vec!["`jobs.p.timeout-minutes` is 30 in yours and 5 in the scaffold's"]
        );
    }

    #[test]
    fn a_key_only_one_file_has_says_which_and_what_an_overwrite_does() {
        let out = explain(true, "a: 1\nnew: true\n", "a: 1\nold: x\n");
        assert_eq!(
            out,
            vec![
                "the scaffold sets `new` to true; yours does not set it",
                "yours sets `old` to \"x\"; the scaffold does not set it, so an overwrite removes it",
            ]
        );
    }

    #[test]
    fn lists_and_groups_are_counted_not_dumped() {
        let out = explain(true, "steps: [1, 2, 3]\n", "steps: [1]\n");
        assert_eq!(
            out,
            vec!["`steps` is a list of 1 item in yours and a list of 3 items in the scaffold's"]
        );
    }

    #[test]
    fn a_long_string_is_cut() {
        let long = "x".repeat(200);
        let out = explain(true, "run: short\n", &format!("run: {long}\n"));
        assert_eq!(out.len(), 1);
        assert!(
            out[0].contains(&format!("{}...", "x".repeat(60))),
            "{out:?}"
        );
        assert!(!out[0].contains(&"x".repeat(61)));
    }

    #[test]
    fn a_text_file_names_the_lines_an_overwrite_would_lose_and_gain() {
        let out = explain(false, "dist/\n.context/\n", "dist/\n.env\n\nbun.lock\n");
        assert_eq!(
            out,
            vec![
                "yours has the line `.env`, which the scaffold's file does not; an overwrite removes it",
                "yours has the line `bun.lock`, which the scaffold's file does not; an overwrite removes it",
                "the scaffold's file has the line `.context/`, which yours does not",
            ]
        );
    }

    #[test]
    fn more_than_eight_differences_are_counted() {
        let rendered: String = (0..12).map(|n| format!("k{n}: 1\n")).collect();
        let out = explain(true, &rendered, "other: 1\n");
        assert_eq!(out.len(), MAX_LINES + 1);
        assert_eq!(out.last().unwrap(), "and 5 more difference(s)");
    }

    #[test]
    fn exactly_eight_differences_are_all_named() {
        let rendered: String = (0..9).map(|n| format!("k{n}: 1\n")).collect();
        let out = explain(true, &rendered, "k0: 1\n");
        assert_eq!(out.len(), MAX_LINES, "eight differences, no count line");
        assert!(out.iter().all(|l| !l.starts_with("and ")), "{out:?}");
    }

    #[test]
    fn a_file_that_is_not_valid_yaml_falls_back_to_lines() {
        let out = explain(true, "a: 1\n", "a: [\n");
        assert!(out[0].starts_with("yours has the line `a: [`"), "{out:?}");
    }

    /// A cut-down pair from the `.plumber.yaml` a consumer kept on migration (#337, #543).
    const PLUMBER_SCAFFOLD: &str = "\
github:
  controls:
    actionsMustBePinnedByCommitSha:
      enabled: true
    githubActionMustComeFromAuthorizedSources:
      enabled: true
      trustedGithubActions:
        - getplumber/plumber
        - jdx/mise-action
    branchMustBeProtected:
      enabled: false
";
    const PLUMBER_KEPT: &str = "\
github:
  controls:
    actionsMustBePinnedByCommitSha:
      enabled: true
    githubActionMustComeFromAuthorizedSources:
      enabled: true
      trustedGithubActions:
        - jdx/mise-action
        - getplumber/plumber
        - peter-evans/find-comment
    containerImageMustNotUseForbiddenTags:
      enabled: true
      tags: [latest, dev, main]
      containerImagesMustBePinnedByDigest: false
    branchMustBeProtected:
      enabled: false
      namePatterns: [main, release/*]
      allowForcePush: false
    workflowMustIncludeRequiredActions:
      enabled: false
      requiredGroups: []
";

    #[test]
    fn additions_name_each_policy_the_kept_file_adds_and_mark_the_inert_ones() {
        assert_eq!(
            additions(true, PLUMBER_SCAFFOLD, PLUMBER_KEPT),
            vec![
                "`github.controls.githubActionMustComeFromAuthorizedSources.trustedGithubActions` gains \"peter-evans/find-comment\"",
                "`github.controls.branchMustBeProtected.namePatterns` = \"main\", \"release/*\" (inert: enabled is false)",
                "`github.controls.branchMustBeProtected.allowForcePush` = false (inert: enabled is false)",
                "`github.controls.containerImageMustNotUseForbiddenTags` = enabled, tags (3 items), containerImagesMustBePinnedByDigest",
                "`github.controls.workflowMustIncludeRequiredActions` = enabled, requiredGroups (0 items) (inert: enabled is false)",
            ]
        );
    }

    #[test]
    fn additions_leave_out_what_only_the_scaffold_sets() {
        assert!(additions(true, "a: 1\nnew: true\n", "a: 1\n").is_empty());
        assert!(additions(true, "steps: [1, 2, 3]\n", "steps: [1]\n").is_empty());
    }

    #[test]
    fn a_value_set_differently_names_both_and_a_weakened_switch_is_not_inert() {
        let out = additions(
            true,
            "check:\n  enabled: true\n  level: 2\n",
            "check:\n  enabled: false\n  level: 3\n",
        );
        assert_eq!(
            out,
            vec![
                "`check.enabled` = false (the scaffold's: true)",
                "`check.level` = 3 (the scaffold's: 2) (inert: enabled is false)",
            ]
        );
    }

    #[test]
    fn list_items_are_compared_by_value_and_added_groups_in_a_list_are_counted() {
        let out = additions(
            true,
            "steps:\n  - uses: a@1\n  - run: x\n",
            "steps:\n  - uses: a@2\n  - run: x\n  - run: y\n  - 7\n",
        );
        assert_eq!(
            out,
            vec![
                "`steps` gains 7",
                "`steps` gains 2 groups the scaffold's list does not have"
            ]
        );
    }

    #[test]
    fn additions_are_never_capped() {
        let kept: String = (0..12).map(|n| format!("k{n}: 1\n")).collect();
        assert_eq!(additions(true, "other: 1\n", &kept).len(), 12);
    }

    #[test]
    fn an_added_list_names_its_plain_values_and_counts_anything_else() {
        assert_eq!(
            additions(
                true,
                "a: 1\n",
                "a: 1\nempty: []\nsteps: [{run: x}]\nnested: [[1], [2]]\ng:\n  inner: {b: 1}\n  flag: true\n"
            ),
            vec![
                "`empty` = an empty list",
                "`steps` = a list of 1 item",
                "`nested` = a list of 2 items",
                "`g` = inner (1 setting), flag",
            ]
        );
    }

    #[test]
    fn an_added_null_and_an_empty_group_are_named() {
        assert_eq!(
            additions(true, "a: 1\n", "a: 1\nb: null\nc: {}\n"),
            vec!["`b` = null", "`c` = an empty group"]
        );
    }

    #[test]
    fn a_text_file_adds_its_own_lines_and_not_its_comments() {
        let out = additions(
            false,
            "dist/\n.context/\n",
            "# secrets\n.env\n\ndist/\nhk.local.pkl\n",
        );
        assert_eq!(out, vec!["the line `.env`", "the line `hk.local.pkl`"]);
    }

    #[test]
    fn additions_of_a_file_that_is_not_valid_yaml_fall_back_to_lines() {
        assert_eq!(additions(true, "a: 1\n", "a: [\n"), vec!["the line `a: [`"]);
    }

    #[test]
    fn identical_files_add_nothing() {
        assert!(additions(true, PLUMBER_KEPT, PLUMBER_KEPT).is_empty());
        assert!(additions(false, "x\n", "x\n").is_empty());
    }
}
