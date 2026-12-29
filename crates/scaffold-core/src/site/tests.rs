use super::*;
use crate::testutil::{Repo, git, git_repo, put};

const IGNORE: (&str, &str) = ("site/.gitignore", "prepared/\nsrc/content/docs/\n");

fn repo(settings: &str, files: &[(&str, &str)]) -> Repo {
    let mut every = vec![IGNORE, ("site/site.json", settings)];
    every.extend(files);
    git_repo(&every)
}

fn problems(settings: &str, files: &[(&str, &str)]) -> Vec<String> {
    let repo = repo(settings, files);
    let Problems(found) = prepare(&repo.root, Some("o/r")).unwrap_err();
    assert!(!repo.root.join("site/prepared").exists());
    found
}

fn read(repo: &Repo, path: &str) -> String {
    std::fs::read_to_string(repo.root.join(path)).unwrap()
}

#[test]
fn the_values_hold_the_address_the_menu_and_the_settings() {
    let repo = repo(
        r#"{"title": "T", "description": "D", "url": "https://e.example/x", "starlight": {"customCss": ["../docs/s.css"]}}"#,
        &[("README.md", "# Home\n")],
    );
    let prepared = prepare(&repo.root, Some("o/r")).unwrap();
    assert_eq!(
        prepared.to_string(),
        "prepared 1 page in site/src/content/docs for https://e.example/x/"
    );
    let values: Value = serde_json::from_str(&read(&repo, "site/prepared/site.json")).unwrap();
    assert_eq!(
        values,
        json!({"site": "https://e.example", "base": "/x/", "starlight": {
            "customCss": ["../docs/s.css"], "title": "T", "description": "D",
            "sidebar": [{"label": "Home", "link": "/"}]}})
    );
}

#[test]
fn the_title_of_the_site_is_the_name_of_the_repository() {
    let repo = repo("{}", &[("README.md", "# Home\n")]);
    prepare(&repo.root, Some("o/name")).unwrap();
    let values: Value = serde_json::from_str(&read(&repo, "site/prepared/site.json")).unwrap();
    assert_eq!(values["starlight"]["title"], "name");
    assert_eq!(values["starlight"].get("description"), None);
}

#[test]
fn a_page_is_copied_with_its_title_its_edit_link_and_its_image() {
    let repo = repo(
        "{}",
        &[
            ("README.md", "# Home\n"),
            (
                "docs/in/A b.md",
                "\u{feff}---\r\nslug: other\r\nowner: me\r\n---\r\n# A\r\n\r\n![i](../i%201.png)\r\n",
            ),
            ("docs/i 1.png", "PNG"),
            ("docs/unused.png", "PNG"),
        ],
    );
    prepare(&repo.root, Some("o/r")).unwrap();
    assert_eq!(
        read(&repo, "site/src/content/docs/in/a-b.md"),
        "---\nowner: me\ntitle: \"A\"\neditUrl: https://github.com/o/r/edit/main/docs/in/A%20b.md\n---\n\n![i](./../_images/docs/i%201.png)\n"
    );
    assert_eq!(
        read(&repo, "site/src/content/docs/_images/docs/i 1.png"),
        "PNG"
    );
    assert!(
        !repo
            .root
            .join("site/src/content/docs/_images/docs/unused.png")
            .exists()
    );
    assert_eq!(git(&repo.root, &["status", "--porcelain"]), "");
}

#[test]
fn a_title_in_the_front_matter_comes_before_the_heading() {
    let repo = repo(
        "{}",
        &[("README.md", "---\ntitle: Front\n---\n# Head\n\nText\n")],
    );
    prepare(&repo.root, Some("o/r")).unwrap();
    let copy = read(&repo, "site/src/content/docs/index.md");
    assert!(
        copy.contains("title: \"Front\"") && copy.ends_with("---\n\nText\n"),
        "{copy}"
    );
}

#[test]
fn a_second_run_writes_the_same_and_forgets_a_removed_page() {
    let repo = repo("{}", &[("README.md", "# Home\n"), ("docs/a.md", "# A\n")]);
    prepare(&repo.root, Some("o/r")).unwrap();
    let first = read(&repo, "site/prepared/site.json");
    prepare(&repo.root, Some("o/r")).unwrap();
    assert_eq!(read(&repo, "site/prepared/site.json"), first);
    std::fs::remove_file(repo.root.join("docs/a.md")).unwrap();
    assert_eq!(prepare(&repo.root, Some("o/r")).unwrap().pages, 1);
    assert!(!repo.root.join("site/src/content/docs/a.md").exists());
}

#[test]
fn problems_name_the_page_and_the_line() {
    let found = problems(
        "{}",
        &[
            ("README.md", "---\nowner: me\n---\n# Home\n\n[a](none.md)\n"),
            ("docs/a.md", "No title\n"),
            ("docs/b.md", "---\n- x\n---\n# B\n"),
        ],
    );
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(
        found[0],
        "README.md:6: none.md is not a file or folder of the repository"
    );
    assert!(
        found[1].starts_with("docs/a.md: the page has no title."),
        "{found:?}"
    );
    assert!(
        found[2].starts_with("docs/b.md: the front matter"),
        "{found:?}"
    );
}

#[test]
fn a_page_that_is_not_text_is_named() {
    let repo = repo("{}", &[("README.md", "# Home\n")]);
    std::fs::write(repo.root.join("README.md"), [b'#', b' ', 0xff]).unwrap();
    let Problems(found) = prepare(&repo.root, Some("o/r")).unwrap_err();
    assert_eq!(found, ["README.md: the page is not UTF-8 text"]);
}

#[test]
fn the_site_needs_an_address_and_a_repository() {
    let home = [("README.md", "# Home\n")];
    let unnamed = repo("{}", &home);
    let Problems(found) = prepare(&unnamed.root, None).unwrap_err();
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("the site has no address."),
        "{found:?}"
    );
    let addressed = repo(r#"{"url": "https://e.example/"}"#, &home);
    assert_eq!(
        prepare(&addressed.root, None).unwrap_err().0,
        [NO_REPOSITORY]
    );
    assert!(problems(r#"{"url": "e.example"}"#, &home)[0].contains("\"e.example\""));
}

#[test]
fn an_earlier_copy_is_kept_when_there_is_a_problem() {
    let repo = repo("{}", &[("README.md", "# Home\n")]);
    prepare(&repo.root, Some("o/r")).unwrap();
    put(&repo.root, "README.md", "no title");
    let error = prepare(&repo.root, Some("o/r")).unwrap_err().to_string();
    assert!(
        error.ends_with("\nsite prepare: 1 problem, nothing was written"),
        "{error}"
    );
    assert!(read(&repo, "site/src/content/docs/index.md").contains("Home"));
}

#[test]
fn a_folder_git_does_not_ignore_is_refused() {
    let repo = git_repo(&[("site/site.json", "{}"), ("README.md", "# Home\n")]);
    let Problems(found) = prepare(&repo.root, Some("o/r")).unwrap_err();
    assert!(found[0].contains("site/.gitignore"), "{found:?}");
    assert!(!repo.root.join("site/src").exists());
}

#[cfg(unix)]
#[test]
fn an_image_that_leads_out_of_the_repository_is_not_published() {
    let repo = repo("{}", &[("README.md", "# Home\n\n![a](a.png)\n")]);
    let outside = tempfile::NamedTempFile::new().unwrap();
    std::os::unix::fs::symlink(outside.path(), repo.root.join("a.png")).unwrap();
    let Problems(found) = prepare(&repo.root, Some("o/r")).unwrap_err();
    assert!(found[0].starts_with("a.png is a link"), "{found:?}");
}
