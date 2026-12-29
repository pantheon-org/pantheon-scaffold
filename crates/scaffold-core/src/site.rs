//! `pantheon-scaffold site prepare`: turns a repository's Markdown into the pages its documentation site is built from (#1031,
//! ADR-0097).
//!
//! It reads `site/site.json`, writes a git-ignored copy of the pages and the values Astro's configuration reads, and never changes a
//! file git tracks. It needs no network. Everything that would publish a broken page is a problem: all of them are listed at once, and
//! nothing is written when there is one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

mod address;
mod config;
mod files;
mod front_matter;
mod links;
mod markdown;
mod output;
mod pages;
#[cfg(test)]
mod tests;

use address::Site;
use config::Settings;
use files::{Files, WRITTEN};
use links::{IMAGES, Resolver};
use pages::Pages;

/// Why nothing was written: every problem found, one line each.
#[derive(Debug, PartialEq, Eq)]
pub struct Problems(pub Vec<String>);

impl std::fmt::Display for Problems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.0.len();
        let noun = if count == 1 { "problem" } else { "problems" };
        write!(
            f,
            "{}\nsite prepare: {count} {noun}, nothing was written",
            self.0.join("\n")
        )
    }
}
impl std::error::Error for Problems {}

impl From<String> for Problems {
    fn from(problem: String) -> Self {
        Self(vec![problem])
    }
}

/// What was written.
#[derive(Debug, PartialEq, Eq)]
pub struct Prepared {
    pub pages: usize,
    /// The site's address.
    pub url: String,
}

impl std::fmt::Display for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let noun = if self.pages == 1 { "page" } else { "pages" };
        write!(
            f,
            "prepared {} {noun} in {} for {}",
            self.pages, WRITTEN[0], self.url
        )
    }
}

/// The pages of the copy, as they are read.
#[derive(Debug, Default)]
struct Copy {
    files: Vec<(String, Vec<u8>)>,
    titles: BTreeMap<String, String>,
    images: BTreeSet<String>,
}

/// Prepares the site of the repository at `root`, which GitHub knows as `repository` (`owner/name`).
///
/// # Errors
/// Returns every problem found when the settings, the list of pages or a page cannot make a site without a broken part, or when git does not ignore the folders the copy goes to. Nothing is written then.
pub fn prepare(root: &Path, repository: Option<&str>) -> Result<Prepared, Problems> {
    let files = Files::of(root)?;
    let settings = config::read(root)?;
    let mut problems: Vec<String> = output::refusal(root).into_iter().collect();
    let site = site(&settings, repository).unwrap_or_else(|problem| {
        problems.push(problem);
        Site::on_github_pages("")
    });
    if repository.is_none() && settings.url.is_some() {
        problems.push(NO_REPOSITORY.to_owned());
    }
    let pages = pages::choose(&settings, &files, &mut problems);
    let resolver = Resolver {
        files: &files,
        slugs: &pages.slugs,
        site: &site,
        repository: repository.unwrap_or_default(),
    };
    let mut copy = read_pages(&resolver, &mut problems);
    copy.images(&files, &mut problems);
    if !problems.is_empty() {
        return Err(Problems(problems));
    }
    let values = values(
        &settings,
        &site,
        &pages,
        &copy.titles,
        repository.unwrap_or_default(),
    );
    copy.files.push((
        format!("{}/site.json", WRITTEN[1]),
        format!("{values:#}\n").into_bytes(),
    ));
    output::write(root, &copy.files)?;
    Ok(Prepared {
        pages: pages.slugs.len(),
        url: format!("{}{}", site.origin, site.base),
    })
}

/// Said when a link to a file outside the site would have nowhere to go.
const NO_REPOSITORY: &str = "the repository on GitHub is not known, and links to its files need it. Set GITHUB_REPOSITORY to its owner/name, or add an `origin` remote on github.com";

fn site(settings: &Settings, repository: Option<&str>) -> Result<Site, String> {
    match (&settings.url, repository) {
        (Some(url), _) => Site::at(url),
        (None, Some(repository)) => Ok(Site::on_github_pages(repository)),
        (None, None) => Err("the site has no address. Set url to it, or set GITHUB_REPOSITORY to the repository's owner/name, or add an `origin` remote on github.com".to_owned()),
    }
}

/// Reads every page and writes its copy, in path order.
fn read_pages(resolver: &Resolver<'_>, problems: &mut Vec<String>) -> Copy {
    let mut copy = Copy::default();
    for (file, slug) in resolver.slugs {
        if let Err(problem) = copy.page(file, slug, resolver, problems) {
            problems.push(format!("{file}: {problem}"));
        }
    }
    copy
}

impl Copy {
    /// Adds one page. What is wrong with its links goes to `problems` with the line; what is wrong with the page itself is the error.
    fn page(
        &mut self,
        file: &str,
        slug: &str,
        resolver: &Resolver<'_>,
        problems: &mut Vec<String>,
    ) -> Result<(), String> {
        let bytes = std::fs::read(resolver.files.content(file)?).map_err(|e| e.to_string())?;
        let text = String::from_utf8(bytes).map_err(|_| "the page is not UTF-8 text")?;
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let front = front_matter::split(&text)?;
        let body = markdown::convert(front.body, &|destination, kind| {
            resolver.resolve(file, destination, kind)
        });
        let lines = body.problems.into_iter();
        problems.extend(lines.map(|(line, p)| format!("{file}:{}: {p}", line + front.above)));
        let title = front.title.clone().or(body.heading).ok_or(
            "the page has no title. Start it with a level-one heading (# Title), or set title in its front matter",
        )?;
        let head = front.with(&title, &resolver.on_github("edit", file));
        let name = if slug.is_empty() { "index" } else { slug };
        let path = format!("{}/{name}.md", WRITTEN[0]);
        self.files
            .push((path, format!("{head}{}", body.text).into_bytes()));
        self.titles.insert(file.to_owned(), title);
        self.images.extend(body.images);
        Ok(())
    }

    /// Adds the images the pages show.
    fn images(&mut self, files: &Files, problems: &mut Vec<String>) {
        for image in &self.images {
            let content = files
                .content(image)
                .and_then(|path| std::fs::read(path).map_err(|e| format!("{image}: {e}")));
            match content {
                Ok(bytes) => self
                    .files
                    .push((format!("{}/{IMAGES}/{image}", WRITTEN[0]), bytes)),
                Err(problem) => problems.push(problem),
            }
        }
    }
}

/// What Astro's configuration reads.
fn values(
    settings: &Settings,
    site: &Site,
    pages: &Pages,
    titles: &BTreeMap<String, String>,
    repository: &str,
) -> Value {
    let name = repository.rsplit('/').next().unwrap_or_default();
    let mut starlight = settings.starlight.clone();
    starlight.insert(
        "title".to_owned(),
        json!(settings.title.as_deref().unwrap_or(name)),
    );
    if let Some(description) = &settings.description {
        starlight.insert("description".to_owned(), json!(description));
    }
    starlight.insert("sidebar".to_owned(), pages.menu(titles));
    json!({"site": site.origin, "base": site.base, "starlight": starlight})
}
