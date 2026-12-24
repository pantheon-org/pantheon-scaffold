//! The option tables of `docs/adopting.md` give each option one row (a repeated `mittsCi` row went unnoticed).

use std::collections::BTreeSet;

use scaffold_package_tests::pkg::read;

#[test]
fn no_table_row_of_the_adopting_page_is_repeated() {
    let mut seen = BTreeSet::new();
    let page = read("docs/adopting.md");
    let mut repeated = Vec::new();
    for line in page.lines() {
        if !line.starts_with('|') {
            // A new table may name the same option again.
            seen.clear();
            continue;
        }
        if let Some(name) = line
            .strip_prefix("| `")
            .and_then(|rest| rest.split('`').next())
            && !seen.insert(name)
        {
            repeated.push(name);
        }
    }
    assert!(repeated.is_empty(), "listed twice: {repeated:?}");
}
