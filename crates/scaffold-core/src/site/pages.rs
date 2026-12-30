//! Which pages are published, at which address, and how the menu lists them.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::address::{slug_of, under};
use super::config::{Entry, Settings};
use super::files::Files;

/// The home page when the settings name none: the first that exists.
const HOMES: [&str; 3] = ["docs/index.md", "docs/README.md", "README.md"];

/// One line of the menu: a page by its path, with the label that replaces its title.
#[derive(Debug, PartialEq, Eq)]
struct Item {
    file: String,
    label: Option<String>,
}

/// The published pages and the menu.
#[derive(Debug, Default)]
pub(super) struct Pages {
    /// The address of each page, by its path in the repository.
    pub(super) slugs: BTreeMap<String, String>,
    /// The pages above the groups.
    top: Vec<Item>,
    groups: Vec<(String, Vec<Item>)>,
}

/// Chooses the pages. What is wrong with the list is added to `problems`, and the rest of it is still chosen.
pub(super) fn choose(settings: &Settings, files: &Files, problems: &mut Vec<String>) -> Pages {
    let home = home(settings, files, problems);
    let mut pages = Pages::default();
    if settings.sections.is_empty() {
        pages.every_document(home.as_deref(), files);
    } else {
        pages.sections(settings, files, problems);
    }
    let listed = pages.items().map(|item| item.file.clone());
    let every: std::collections::BTreeSet<String> = listed.chain(home.clone()).collect();
    let mut at: BTreeMap<String, String> = BTreeMap::new();
    for file in every {
        let slug = if home.as_ref() == Some(&file) {
            String::new()
        } else {
            slug_of(&file)
        };
        if let Some(other) = at.insert(slug.clone(), file.clone()) {
            problems.push(format!(
                "{other} and {file} have the same address, /{}. Rename one, or list the pages in sections and leave one out",
                under(&slug)
            ));
        }
        pages.slugs.insert(file, slug);
    }
    pages
}

fn home(settings: &Settings, files: &Files, problems: &mut Vec<String>) -> Option<String> {
    let found = match &settings.home {
        Some(path) => files.markdown(path).into_iter().find(|file| file == path),
        None => HOMES
            .iter()
            .find(|path| !files.markdown(path).is_empty())
            .map(|path| (*path).to_owned()),
    };
    if found.is_none() {
        problems.push(match &settings.home {
            Some(path) => format!("the home page {path} is not a Markdown file of the repository"),
            None => format!(
                "the site has no home page: write {}, or name another page in home",
                HOMES.join(", ")
            ),
        });
    }
    found
}

impl Pages {
    fn items(&self) -> impl Iterator<Item = &Item> {
        self.top
            .iter()
            .chain(self.groups.iter().flat_map(|(_, items)| items))
    }

    /// With no sections: the home page, the pages directly in `docs/`, then one group for each folder below it.
    fn every_document(&mut self, home: Option<&str>, files: &Files) {
        let item = |file: String| Item { file, label: None };
        self.top.extend(home.map(|file| item(file.to_owned())));
        let mut groups: BTreeMap<String, Vec<Item>> = BTreeMap::new();
        for file in files.markdown("docs/**/*.md") {
            if Some(file.as_str()) == home {
                continue;
            }
            let below = file.strip_prefix("docs/").unwrap_or(&file);
            match below.rsplit_once('/').map(|(folder, _)| folder.to_owned()) {
                Some(folder) => groups.entry(folder).or_default().push(item(file)),
                None => self.top.push(item(file)),
            }
        }
        self.groups = groups.into_iter().collect();
    }

    fn sections(&mut self, settings: &Settings, files: &Files, problems: &mut Vec<String>) {
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for section in &settings.sections {
            let label = section.label.as_str();
            if section.pages.is_empty() {
                problems.push(format!("the section {label:?} lists no page"));
            }
            let mut items = Vec::new();
            for entry in &section.pages {
                for file in matched(entry, label, files, problems) {
                    match seen.insert(file.file.clone(), label) {
                        Some(first) => problems.push(format!(
                            "{} is listed twice, in {first:?} and in {label:?}",
                            file.file
                        )),
                        None => items.push(file),
                    }
                }
            }
            self.groups.push((label.to_owned(), items));
        }
    }

    /// The menu as Starlight reads it.
    pub(super) fn menu(&self, titles: &BTreeMap<String, String>) -> Value {
        let entry = |item: &Item| {
            let label = item.label.as_ref().or_else(|| titles.get(&item.file));
            let slug = self.slugs.get(&item.file).map_or("", String::as_str);
            json!({"label": label, "link": format!("/{}", under(slug))})
        };
        let groups = self.groups.iter().map(|(label, items)| {
            json!({"label": label, "items": items.iter().map(entry).collect::<Vec<_>>()})
        });
        self.top.iter().map(entry).chain(groups).collect()
    }
}

/// The pages one entry of a section stands for.
fn matched(entry: &Entry, section: &str, files: &Files, problems: &mut Vec<String>) -> Vec<Item> {
    let found = files.markdown(&entry.path);
    if found.is_empty() {
        problems.push(format!(
            "in the section {section:?}, {} matches no Markdown file",
            entry.path
        ));
    }
    if let (Some(label), 2..) = (&entry.label, found.len()) {
        problems.push(format!(
            "in the section {section:?}, {} matches {} pages, and the label {label:?} can name only one",
            entry.path,
            found.len()
        ));
    }
    found
        .into_iter()
        .map(|file| Item {
            file,
            label: entry.label.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::git_repo;

    /// The menu, the pages and the problems. Each page's title is its path.
    fn chosen(settings: &str, paths: &[&str]) -> (Value, Vec<(String, String)>, Vec<String>) {
        let contents: Vec<(&str, &str)> = paths.iter().map(|path| (*path, "x")).collect();
        let repo = git_repo(&contents);
        let mut problems = Vec::new();
        let settings: Settings = serde_json::from_str(settings).unwrap();
        let pages = choose(&settings, &Files::of(&repo.root).unwrap(), &mut problems);
        let titles = pages.slugs.keys().map(|k| (k.clone(), k.clone())).collect();
        (
            pages.menu(&titles),
            pages.slugs.into_iter().collect(),
            problems,
        )
    }

    fn entry(label: &str, link: &str) -> Value {
        json!({"label": label, "link": link})
    }

    #[test]
    fn with_no_sections_the_folders_are_the_menu() {
        let (menu, _, problems) = chosen(
            "{}",
            &[
                "README.md",
                "docs/b.md",
                "docs/a.md",
                "docs/z/2.md",
                "docs/z/1.md",
                "docs/m/n/o.md",
                "src/x.md",
            ],
        );
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            menu,
            json!([
                entry("README.md", "/"),
                entry("docs/a.md", "/a/"),
                entry("docs/b.md", "/b/"),
                {"label": "m/n", "items": [entry("docs/m/n/o.md", "/m/n/o/")]},
                {"label": "z", "items": [entry("docs/z/1.md", "/z/1/"), entry("docs/z/2.md", "/z/2/")]},
            ])
        );
    }

    #[test]
    fn the_home_page_is_the_first_that_exists() {
        for (paths, home) in [
            (vec!["README.md", "docs/README.md"], "docs/README.md"),
            (vec!["README.md", "docs/index.md"], "docs/index.md"),
            (vec!["README.md"], "README.md"),
        ] {
            let (menu, pages, problems) = chosen("{}", &paths);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(pages, [(home.to_owned(), String::new())]);
            assert_eq!(menu, json!([entry(home, "/")]));
        }
    }

    #[test]
    fn a_named_home_page_has_the_address_of_the_site() {
        let (_, pages, problems) = chosen(
            r#"{"home": "docs/start.md"}"#,
            &["docs/start.md", "docs/a.md"],
        );
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(pages[1], ("docs/start.md".to_owned(), String::new()));
    }

    #[test]
    fn no_home_page_is_a_problem() {
        assert!(
            chosen("{}", &["docs/a.md"]).2[0]
                .contains("no home page: write docs/index.md, docs/README.md, README.md")
        );
        for home in ["docs/none.md", "docs/*.md"] {
            let (_, _, problems) = chosen(
                &format!(r#"{{"home": "{home}"}}"#),
                &["docs/a.md", "README.md"],
            );
            assert_eq!(
                problems,
                [format!(
                    "the home page {home} is not a Markdown file of the repository"
                )]
            );
        }
    }

    #[test]
    fn sections_are_the_pages_and_the_menu_and_home_is_always_published() {
        let (menu, pages, problems) = chosen(
            r#"{"sections": [{"label": "S", "pages": [{"path": "docs/b.md", "label": "Bee"}, {"path": "docs/in/*.md"}]}]}"#,
            &[
                "README.md",
                "docs/a.md",
                "docs/b.md",
                "docs/in/c.md",
                "docs/in/d.md",
            ],
        );
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            menu,
            json!([{"label": "S", "items": [
                entry("Bee", "/b/"), entry("docs/in/c.md", "/in/c/"), entry("docs/in/d.md", "/in/d/"),
            ]}])
        );
        let published: Vec<&str> = pages.iter().map(|(file, _)| file.as_str()).collect();
        assert_eq!(
            published,
            ["README.md", "docs/b.md", "docs/in/c.md", "docs/in/d.md"]
        );
    }

    #[test]
    fn everything_wrong_with_the_sections_is_listed() {
        let (_, _, problems) = chosen(
            r#"{"sections": [
                {"label": "A", "pages": [{"path": "docs/*.md", "label": "One"}, {"path": "docs/none.md"}]},
                {"label": "B", "pages": [{"path": "docs/a.md"}]},
                {"label": "C", "pages": []}]}"#,
            &["README.md", "docs/a.md", "docs/b.md"],
        );
        assert_eq!(
            problems,
            [
                r#"in the section "A", docs/*.md matches 2 pages, and the label "One" can name only one"#,
                r#"in the section "A", docs/none.md matches no Markdown file"#,
                r#"docs/a.md is listed twice, in "A" and in "B""#,
                r#"the section "C" lists no page"#,
            ]
        );
    }

    #[test]
    fn two_pages_with_one_address_are_a_problem() {
        let (_, _, problems) = chosen("{}", &["README.md", "docs/a b.md", "docs/a.b.md"]);
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0].starts_with("docs/a b.md and docs/a.b.md have the same address, /a-b/."),
            "{problems:?}"
        );
    }
}
