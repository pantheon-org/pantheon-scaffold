//! `site/site.json`: what the options say, as the package renders it.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};

/// Where the settings are, from the repository's root.
pub(super) const SETTINGS: &str = "site/site.json";

/// The Starlight settings the command writes itself, and the option each one comes from.
const TAKEN: [(&str, &str); 3] = [
    ("title", "title"),
    ("description", "description"),
    ("sidebar", "sections"),
];

/// The site as the repository's config describes it.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Settings {
    pub(super) title: Option<String>,
    pub(super) description: Option<String>,
    pub(super) url: Option<String>,
    pub(super) home: Option<String>,
    pub(super) sections: Vec<Section>,
    /// Passed to Starlight as it is.
    pub(super) starlight: Map<String, Value>,
}

/// One group of the menu.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Section {
    pub(super) label: String,
    pub(super) pages: Vec<Entry>,
}

/// A page, or a glob that stands for several.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub(super) path: String,
    pub(super) label: Option<String>,
}

/// Reads the settings of the repository at `root`.
pub(super) fn read(root: &Path) -> Result<Settings, String> {
    let text = std::fs::read_to_string(root.join(SETTINGS)).map_err(|e| {
        format!("{SETTINGS}: {e}. This command prepares the site that file describes, so run it in a repository that has one")
    })?;
    let settings: Settings = serde_json::from_str(&text).map_err(|e| format!("{SETTINGS}: {e}"))?;
    match TAKEN
        .iter()
        .find(|(name, _)| settings.starlight.contains_key(*name))
    {
        Some((name, option)) => Err(format!(
            "{SETTINGS}: `{name}` cannot be a Starlight setting, because the site writes it itself. Use the site's `{option}` option"
        )),
        None => Ok(settings),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::put;

    fn read_text(text: &str) -> Result<Settings, String> {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), SETTINGS, text);
        read(dir.path())
    }

    #[test]
    fn every_setting_is_read() {
        let settings = read_text(
            r#"{"title": "T", "description": "D", "url": "https://a.example/", "home": "README.md",
                "sections": [{"label": "L", "pages": [{"path": "docs/*.md"}, {"path": "a.md", "label": "A"}]}],
                "starlight": {"customCss": ["../docs/site.css"]}}"#,
        )
        .unwrap();
        assert_eq!(settings.title.as_deref(), Some("T"));
        assert_eq!(settings.description.as_deref(), Some("D"));
        assert_eq!(settings.url.as_deref(), Some("https://a.example/"));
        assert_eq!(settings.home.as_deref(), Some("README.md"));
        assert_eq!(settings.sections[0].label, "L");
        assert_eq!(settings.sections[0].pages[1].label.as_deref(), Some("A"));
        assert!(settings.starlight.contains_key("customCss"));
    }

    #[test]
    fn an_empty_object_is_the_defaults() {
        let settings = read_text("{}").unwrap();
        assert!(settings.sections.is_empty() && settings.home.is_none());
    }

    #[test]
    fn a_missing_file_and_a_misspelt_setting_are_named() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            read(dir.path())
                .unwrap_err()
                .starts_with("site/site.json: ")
        );
        assert!(
            read_text(r#"{"titel": "T"}"#)
                .unwrap_err()
                .contains("titel")
        );
    }

    #[test]
    fn a_starlight_setting_the_site_writes_is_refused() {
        for (name, option) in TAKEN {
            let error = read_text(&format!(r#"{{"starlight": {{"{name}": "x"}}}}"#)).unwrap_err();
            assert!(error.contains(&format!("`{name}` cannot")), "{error}");
            assert!(error.contains(&format!("`{option}` option")), "{error}");
        }
    }
}
