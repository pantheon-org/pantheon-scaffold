//! The catalog of Builtins the `builtins` command lists. The package makes it (`pkl/Catalog.pkl`), so it is about the version a repository
//! pins; this module only reads and prints it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::doctor::version_from_package_uri;

/// Every Builtin of a package, as one config sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    /// The `package://` URI the config amends. Absent for a local package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_uri: Option<String>,
    /// The Builtins, in name order.
    pub builtins: Vec<Builtin>,
}

/// One Builtin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Builtin {
    /// The name, as `options.without` takes it.
    pub name: String,
    /// What it does, in one line.
    pub summary: String,
    /// Whether the config switches it on and renders it.
    pub on: bool,
    /// What to do to switch it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switch_on: Option<String>,
    /// Why it is off when no option would switch it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Reads the catalog the package rendered.
///
/// # Errors
/// Returns an error when the value does not have the shape of a catalog.
pub fn parse(value: serde_json::Value) -> Result<Catalog, serde_json::Error> {
    serde_json::from_value(value)
}

/// The first words of the list [`offers`] makes. The upgrade workflow looks for them in the log of `upgrade`
/// (`pkl/Builtins/upgrade/Builtin.pkl`).
pub const OFFERS: &str = "Builtins this repository does not use";

/// The Builtins that are off and that an option would switch on, for the end of a `migrate` or `upgrade` report. `before` holds the names
/// the version an upgrade came from has: a Builtin that is not among them is marked as new.
#[must_use]
pub fn offers(catalog: &Catalog, before: Option<&BTreeSet<String>>) -> Vec<String> {
    let off: Vec<(&Builtin, &String)> = catalog
        .builtins
        .iter()
        .filter(|b| !b.on)
        .filter_map(|b| b.switch_on.as_ref().map(|how| (b, how)))
        .collect();
    if off.is_empty() {
        return vec![format!("{OFFERS}: none")];
    }
    let mut lines = vec![format!("{OFFERS}, and how to switch each one on:")];
    for (builtin, how) in off {
        let new = if before.is_some_and(|names| !names.contains(&builtin.name)) {
            " (new)"
        } else {
            ""
        };
        lines.push(format!("  {}{new}: {}", builtin.name, builtin.summary));
        lines.push(format!("    -> {how}"));
    }
    lines
}

/// The message for a failed read: a package older than the command gets the way out, and every other problem stays as pkl wrote it.
#[must_use]
pub fn explain(problem: &str) -> String {
    if problem.contains("Cannot find property `catalog`") {
        "this package version has no list of its Builtins: it is older than the `builtins` command. Move to a newer release with `pantheon-scaffold upgrade <version>`, or read docs/feature-toggles.md of pantheon-scaffold.".to_owned()
    } else {
        problem.to_owned()
    }
}

/// The list for a person: what is on, then what is off with how to switch it on.
#[must_use]
pub fn render_text(catalog: &Catalog) -> String {
    let (on, off): (Vec<&Builtin>, Vec<&Builtin>) = catalog.builtins.iter().partition(|b| b.on);
    let version = catalog
        .package_uri
        .as_deref()
        .and_then(version_from_package_uri)
        .map_or_else(|| "a local package".to_owned(), |v| format!("package {v}"));
    let width = catalog
        .builtins
        .iter()
        .map(|b| b.name.len())
        .max()
        .unwrap_or(0);
    let mut lines = vec![format!(
        "{} Builtins in {version}: {} on, {} off",
        catalog.builtins.len(),
        on.len(),
        off.len()
    )];
    if !on.is_empty() {
        lines.extend([String::new(), "On:".to_owned()]);
        lines.extend(on.iter().map(|b| row(b, width)));
    }
    if !off.is_empty() {
        lines.extend([String::new(), "Off:".to_owned()]);
        for builtin in off {
            lines.push(row(builtin, width));
            if let Some(how) = builtin.switch_on.as_ref().or(builtin.note.as_ref()) {
                lines.push(format!("  {:width$}  -> {how}", ""));
            }
        }
    }
    lines.join("\n")
}

fn row(builtin: &Builtin, width: usize) -> String {
    format!("  {:width$}  {}", builtin.name, builtin.summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn catalog(uri: Option<&str>) -> Catalog {
        parse(json!({
            "packageUri": uri,
            "builtins": [
                {"name": "hk", "summary": "Renders the hooks", "on": true},
                {"name": "codeql", "summary": "Scans the code", "on": false, "switchOn": "set `codeql = true` in options"},
                {"name": "rust-ci", "summary": "Tests a workspace", "on": false, "note": "not for a repository with ecosystem = \"typescript\""}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn the_list_shows_what_is_on_and_how_to_switch_on_the_rest() {
        let uri = "package://pkg.example.org/pantheon-scaffold@0.14.0::sha256:abc#/Config.pkl";
        assert_eq!(
            render_text(&catalog(Some(uri))),
            "3 Builtins in package 0.14.0: 1 on, 2 off\n\
             \n\
             On:\n\
             \x20 hk       Renders the hooks\n\
             \n\
             Off:\n\
             \x20 codeql   Scans the code\n\
             \x20          -> set `codeql = true` in options\n\
             \x20 rust-ci  Tests a workspace\n\
             \x20          -> not for a repository with ecosystem = \"typescript\""
        );
    }

    #[test]
    fn a_local_package_has_no_version_and_an_empty_group_has_no_heading() {
        let mut all_on = catalog(None);
        all_on.builtins.truncate(1);
        assert_eq!(
            render_text(&all_on),
            "1 Builtins in a local package: 1 on, 0 off\n\nOn:\n  hk  Renders the hooks"
        );
        all_on.builtins[0].on = false;
        let text = render_text(&all_on);
        assert!(!text.contains("On:"), "{text}");
        assert!(text.ends_with("Off:\n  hk  Renders the hooks"), "{text}");
    }

    #[test]
    fn the_json_leaves_out_what_does_not_apply() {
        let text = serde_json::to_string(&catalog(None)).unwrap();
        assert!(!text.contains("packageUri"), "{text}");
        assert!(text.contains(r#"{"name":"hk","summary":"Renders the hooks","on":true}"#));
        assert!(text.contains(r#""switchOn":"set `codeql = true` in options""#));
    }

    #[test]
    fn the_offers_are_the_builtins_an_option_switches_on_and_the_new_ones_are_marked() {
        let catalog = catalog(None);
        assert_eq!(
            offers(&catalog, None),
            [
                "Builtins this repository does not use, and how to switch each one on:",
                "  codeql: Scans the code",
                "    -> set `codeql = true` in options"
            ]
        );
        let names = |list: &[&str]| list.iter().map(|n| (*n).to_owned()).collect();
        assert_eq!(
            offers(&catalog, Some(&names(&["hk"])))[1],
            "  codeql (new): Scans the code"
        );
        assert_eq!(
            offers(&catalog, Some(&names(&["hk", "codeql"])))[1],
            "  codeql: Scans the code"
        );
    }

    #[test]
    fn nothing_to_offer_is_said_in_one_line() {
        let mut catalog = catalog(None);
        catalog.builtins[1].on = true;
        assert_eq!(
            offers(&catalog, None),
            ["Builtins this repository does not use: none"]
        );
    }

    #[test]
    fn a_package_older_than_the_command_is_explained_and_other_problems_are_kept() {
        let old = explain("–– Pkl Error ––\nCannot find property `catalog`.");
        assert!(old.contains("older than the `builtins` command"), "{old}");
        assert!(old.contains("upgrade <version>"), "{old}");
        assert_eq!(
            explain("options.toolchain is missing"),
            "options.toolchain is missing"
        );
    }
}
