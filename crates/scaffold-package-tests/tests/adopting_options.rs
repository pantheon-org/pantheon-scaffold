//! The tables of `docs/adopting.md` give each option and command one row (a repeated `mittsCi` row went unnoticed).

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
        // The first cell whole: two rows about one command may differ after its name.
        if let Some(name) = line.split('|').nth(1).map(str::trim)
            && name.starts_with('`')
            && !seen.insert(name)
        {
            repeated.push(name);
        }
    }
    assert!(repeated.is_empty(), "listed twice: {repeated:?}");
}
