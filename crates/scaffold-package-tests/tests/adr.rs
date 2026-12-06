//! The architecture decision records: every ADR file is listed in the index, with the status and date its own header gives, and the
//! numbers run without a gap or a repeat. A new ADR that is not in the index fails here instead of being missed by a reader.

use std::fs;

use scaffold_package_tests::pkg::{read, root};

/// The ADR files: `NNNN-title.md`, sorted by name.
fn adrs() -> Vec<String> {
    let dir = root().join("docs/adr");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            n.ends_with(".md")
                && n.len() > 5
                && n.as_bytes()[..4].iter().all(u8::is_ascii_digit)
                && n.as_bytes()[4] == b'-'
        })
        .collect();
    names.sort();
    names
}

/// The text after `- **<label>:** ` in an ADR's header, if it has that line.
fn field(text: &str, label: &str) -> Option<String> {
    let prefix = format!("- **{label}:** ");
    text.lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .map(str::to_string)
}

#[test]
fn the_adrs_are_numbered_without_a_gap_or_a_repeat() {
    let adrs = adrs();
    assert!(!adrs.is_empty(), "docs/adr holds no ADR");
    for (i, name) in adrs.iter().enumerate() {
        let number: usize = name[..4].parse().expect("four digits");
        assert_eq!(
            number,
            i + 1,
            "{name}: ADR numbers must run 0001, 0002, ... without a gap or a repeat"
        );
    }
}

#[test]
fn every_adr_has_a_title_a_status_and_a_date_and_is_listed_in_the_index() {
    let index = read("docs/adr/README.md");
    for name in adrs() {
        let text = read(&format!("docs/adr/{name}"));
        let number = &name[..4];
        let title = text
            .lines()
            .next()
            .and_then(|l| l.strip_prefix(&format!("# ADR-{number}: ")))
            .unwrap_or_else(|| panic!("{name}: the first line must be `# ADR-{number}: <title>`"));
        let status = field(&text, "Status").unwrap_or_else(|| panic!("{name}: no Status line"));
        let date = field(&text, "Date").unwrap_or_else(|| panic!("{name}: no Date line"));
        assert!(
            date.len() >= 10
                && date[..10]
                    .chars()
                    .enumerate()
                    .all(|(i, c)| if i == 4 || i == 7 {
                        c == '-'
                    } else {
                        c.is_ascii_digit()
                    }),
            "{name}: Date must start with YYYY-MM-DD, got {date:?}"
        );
        assert!(
            field(&text, "Provenance").is_some(),
            "{name}: no Provenance line"
        );
        let status_word = status.split([' ', '(']).next().unwrap_or("");
        assert!(
            ["Proposed", "Accepted", "Superseded", "Deprecated"].contains(&status_word),
            "{name}: Status must start with Proposed, Accepted, Superseded or Deprecated, got {status:?}"
        );
        let row = format!(
            "| [{number}]({name}) | {title} | {status_word} | {} |",
            &date[..10]
        );
        assert!(
            index.contains(&row),
            "docs/adr/README.md has no row `{row}`: add it, with the same title, status and date as the ADR"
        );
    }
}
