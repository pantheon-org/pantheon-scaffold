//! Plain-language account of how a drifted file differs from the Builtin's file, for the person onboarding a repository. Each
//! line says what the repository has, what the scaffold's file has, and so what an overwrite would change. YAML files are compared
//! by value, so quoting, comments and layout never show; any other file is compared by line, ignoring blank lines.

use serde_json::Value;

use crate::equality::parse_yaml;

/// The most changes named for one file; the rest are counted.
const MAX_LINES: usize = 8;
/// The longest value or line shown, in characters.
const MAX_SHOWN: usize = 60;

/// What is different between `rendered` (the scaffold's file) and `on_disk` (the repository's file), one sentence each. `yaml` selects
/// the by-value comparison; a file that does not parse as YAML falls back to the line comparison.
pub fn explain(yaml: bool, rendered: &str, on_disk: &str) -> Vec<String> {
    let parsed = if yaml {
        parse_yaml(rendered)
            .and_then(|a| parse_yaml(on_disk).map(|b| (a, b)))
            .ok()
    } else {
        None
    };
    let lines = match parsed {
        Some((scaffold, yours)) => {
            let mut out = Vec::new();
            values(Some(&scaffold), Some(&yours), "", &mut out);
            out
        }
        None => text_lines(rendered, on_disk),
    };
    capped(lines)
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

fn values(scaffold: Option<&Value>, yours: Option<&Value>, path: &str, out: &mut Vec<String>) {
    if scaffold == yours {
        return;
    }
    let name = if path.is_empty() {
        "the file".to_owned()
    } else {
        format!("`{path}`")
    };
    match (scaffold, yours) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let mut keys: Vec<&String> = a.keys().collect();
            keys.extend(b.keys().filter(|k| !a.contains_key(*k)));
            for key in keys {
                let next = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                values(a.get(key), b.get(key), &next, out);
            }
        }
        (Some(a), None) => out.push(format!(
            "the scaffold sets {name} to {}; yours does not set it",
            describe(a)
        )),
        (None, Some(b)) => out.push(format!(
            "yours sets {name} to {}; the scaffold does not set it, so an overwrite removes it",
            describe(b)
        )),
        (Some(a), Some(b)) => out.push(format!(
            "{name} is {} in yours and {} in the scaffold's",
            describe(b),
            describe(a)
        )),
        (None, None) => {}
    }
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
}
