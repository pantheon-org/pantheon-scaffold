//! The YAML block at the top of a page. The site needs its title, and writes three of its keys; every other line is kept as it is.

use regex::Regex;
use serde_json::Value;

use crate::equality::parse_yaml;

use super::error::SiteError;

/// The block of one page, and the text below it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Page<'a> {
    pub(super) title: Option<String>,
    /// The lines of the block, without the keys the site writes.
    kept: String,
    pub(super) body: &'a str,
    /// How many lines are above the body.
    pub(super) above: usize,
}

/// Splits a page into its front matter and its body.
pub(super) fn split(text: &str) -> Result<Page<'_>, SiteError> {
    let Some((block, body)) = block_of(text) else {
        return Ok(Page {
            title: None,
            kept: String::new(),
            body: text,
            above: 0,
        });
    };
    let title = match parse_yaml(block).map_err(SiteError::FrontMatter)? {
        Value::Null => None,
        Value::Object(keys) => match keys.get("title") {
            Some(Value::String(title)) => Some(title.trim().to_owned()),
            Some(Value::Number(number)) => Some(number.to_string()),
            _ => None,
        },
        _ => return Err(SiteError::FrontMatterNotKeys),
    };
    Ok(Page {
        title: title.filter(|t| !t.is_empty()),
        kept: without_written_keys(block),
        body,
        above: text[..text.len() - body.len()].matches('\n').count(),
    })
}

/// The text between the first line, `---`, and the next one like it, and what follows.
fn block_of(text: &str) -> Option<(&str, &str)> {
    let shape =
        Regex::new(r"\A---[ \t]*\n((?s:.*?\n)??)---[ \t]*(?:\n|\z)").expect("a valid pattern");
    let found = shape.captures(text)?;
    Some((found.get(1)?.as_str(), &text[found.get(0)?.end()..]))
}

/// Leaves out `title`, `slug` and `editUrl`, each with the lines that continue its value.
fn without_written_keys(block: &str) -> String {
    let written = Regex::new(r#"^["']?(?:title|slug|editUrl)["']?\s*:"#).expect("a valid pattern");
    let mut dropping = false;
    block
        .split_inclusive('\n')
        .filter(|line| {
            let continues = line.trim().is_empty() || line.starts_with([' ', '\t']);
            dropping = written.is_match(line) || (dropping && continues);
            !dropping
        })
        .collect()
}

impl Page<'_> {
    /// The front matter of the copy.
    pub(super) fn with(&self, title: &str, edit: &str) -> String {
        let title = Value::String(title.to_owned());
        format!("---\n{}title: {title}\neditUrl: {edit}\n---\n", self.kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_without_front_matter_is_all_body() {
        for text in [
            "# A\n",
            "",
            "---\nno end\n",
            "\n---\ntitle: A\n---\n",
            "--- x\n---\n",
        ] {
            let page = split(text).unwrap();
            assert_eq!(
                (page.body, page.title, page.above),
                (text, None, 0),
                "{text:?}"
            );
        }
    }

    #[test]
    fn the_title_is_read_and_the_other_keys_are_kept() {
        let page =
            split("---\n# note\ntitle: 'A: b'\ndate: 2026-01-02\nslug: x/y\n---\nBody\n").unwrap();
        assert_eq!(page.title.as_deref(), Some("A: b"));
        assert_eq!((page.body, page.above), ("Body\n", 6));
        assert_eq!(
            page.with("A \"b\"", "https://e.example/"),
            "---\n# note\ndate: 2026-01-02\ntitle: \"A \\\"b\\\"\"\neditUrl: https://e.example/\n---\n"
        );
    }

    #[test]
    fn a_written_key_goes_with_the_lines_of_its_value() {
        let page = split(
            "---\n\"title\": >\n  Long\n\n  title\ntags:\n  - a\neditUrl: false\nslugs: 1\n---\n",
        )
        .unwrap();
        assert_eq!(page.title.as_deref(), Some("Long\ntitle"));
        assert_eq!(page.kept, "tags:\n  - a\nslugs: 1\n");
    }

    #[test]
    fn a_title_that_says_nothing_is_none() {
        for block in ["", "title:\n", "title: ''\n", "title: [a]\n", "other: 1\n"] {
            let text = format!("---\n{block}---\n");
            assert_eq!(split(&text).unwrap().title, None, "{block:?}");
        }
        assert_eq!(
            split("---\ntitle: 42\n---").unwrap().title.as_deref(),
            Some("42")
        );
    }

    #[test]
    fn front_matter_that_is_not_keys_is_refused() {
        assert!(
            split("---\na: [\n---\n")
                .unwrap_err()
                .to_string()
                .contains("invalid YAML")
        );
        assert!(
            split("---\n- a\n---\n")
                .unwrap_err()
                .to_string()
                .contains("not a list of keys")
        );
    }
}
