//! The `astro-site` builtin (#1031, ADR-0097): six owned files in `site/`, three mise tasks, the `pages` workflow set up from the site, and
//! the package files left out of Renovate. Off by default. The `Site builds` job of CI builds the rendered site with npm; these tests fix
//! what is rendered, with no network.

use std::path::Path;

use scaffold_core::workflow_path;
use scaffold_package_tests::cli::run;
use scaffold_package_tests::pkg::{actionlint, content, eval_with, file, paths, read, root};
use scaffold_package_tests::repo::{get, git_repo, put, temp_dir};
use scaffold_package_tests::{parse_toml, parse_yaml};
use serde_json::{Value, json};

const SITE: &str = "astroSite = new {}";
const BUN: &str = "astroSite = new { runtime = \"bun\" }";
const PAGES_WORKFLOW: &str = workflow_path!("repo-pages.yml");
const HK_SHARED: &str = ".github/hk.shared.pkl";

/// Every file the builtin renders.
const FILES: [&str; 6] = [
    "site/.gitignore",
    "site/astro.config.mjs",
    "site/package-lock.json",
    "site/package.json",
    "site/site.json",
    "site/src/content.config.mjs",
];

/// A consumer's config with these options, whose files pass through `change`.
fn config(options: &str, change: &str) -> String {
    format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         import \"file://{root}/pkl/Presets.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files = {change}(new Mapping {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options)\n\
           ...Builtins.miseFiles(options); ...Builtins.hkFiles(options) }})\n",
        root = root().to_string_lossy()
    )
}

fn try_render(options: &str, change: &str) -> Result<Value, String> {
    let dir = temp_dir();
    let path = dir.path().join("astro-site.pkl");
    std::fs::write(&path, config(options, change)).unwrap();
    eval_with(&path, false, "")
}

fn render(options: &str) -> Value {
    try_render(options, "").unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn error_of(options: &str) -> String {
    try_render(options, "").expect_err("the options are not valid")
}

fn site_paths(contract: &Value) -> Vec<String> {
    let mut found: Vec<String> = paths(contract)
        .into_iter()
        .filter(|p| p.starts_with("site/"))
        .collect();
    found.sort();
    found
}

fn json_file(contract: &Value, path: &str) -> Value {
    serde_json::from_str(content(contract, path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn tasks(contract: &Value) -> Value {
    serde_json::to_value(&parse_toml(content(contract, ".mise.toml"))["tasks"]).unwrap()
}

/// The step of the `build` job of the pages workflow with this name.
fn build_step(contract: &Value, name: &str) -> Value {
    let workflow = parse_yaml(content(contract, PAGES_WORKFLOW)).expect("the workflow parses");
    workflow["jobs"]["build"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("no step {name}: {workflow}"))
        .clone()
}

/// The install task, the build task and the folder of the pages workflow.
fn build_of(contract: &Value) -> (Value, Value, Value) {
    (
        build_step(contract, "Install dependencies")["env"]["INSTALL_TASK"].clone(),
        build_step(contract, "Build the site")["env"]["BUILD_TASK"].clone(),
        build_step(contract, "Upload the site")["with"]["path"].clone(),
    )
}

/// The version Tools.pkl pins for `tool`.
fn pinned(tool: &str) -> String {
    let start = format!("const {tool}: String = \"");
    let text = read("pkl/Tools.pkl");
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(&start))
        .unwrap_or_else(|| panic!("Tools.pkl pins no {tool}"));
    line.trim_end_matches('"').to_owned()
}

fn package_rule(contract: &Value) -> Vec<String> {
    let text: String = content(contract, ".github/renovate.json5")
        .lines()
        .filter(|l| !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let renovate: Value = serde_json::from_str(&text).expect("JSON below the comments");
    let rule = renovate["packageRules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| {
            r["description"]
                .as_str()
                .is_some_and(|d| d.starts_with("The files the scaffold renders"))
        })
        .expect("the rule for the rendered files")
        .clone();
    assert_eq!(rule["enabled"], json!(false));
    serde_json::from_value(rule["matchFileNames"].clone()).unwrap()
}

#[test]
fn a_consumer_that_does_not_opt_in_gets_no_site_task_or_workflow() {
    let contract = render("updater = \"renovate\"");
    assert_eq!(site_paths(&contract), Vec::<String>::new());
    assert!(!paths(&contract).contains(&PAGES_WORKFLOW.to_owned()));
    for path in [".mise.toml", HK_SHARED, "mise.toml", ".gitignore"] {
        assert!(!content(&contract, path).contains("site"), "{path}");
    }
    assert!(
        !package_rule(&contract)
            .iter()
            .any(|p| p.starts_with("site/"))
    );
}

#[test]
fn opting_in_renders_six_owned_files_that_name_their_builtin() {
    let contract = render(SITE);
    assert_eq!(site_paths(&contract), FILES);
    for path in FILES {
        assert_eq!(file(&contract, path)["class"], "owned", "{path}");
        assert_eq!(file(&contract, path)["builtins"], json!(["astro-site"]));
    }
}

#[test]
fn the_packages_are_pinned_exactly_and_the_lock_names_the_same_versions() {
    let contract = render(SITE);
    let package = json_file(&contract, "site/package.json");
    let lock = json_file(&contract, "site/package-lock.json");
    let dependencies = package["dependencies"].as_object().unwrap();
    let mut names: Vec<&str> = dependencies.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["@astrojs/starlight", "astro", "starlight-links-validator"]
    );
    assert_eq!(
        lock["packages"][""]["dependencies"],
        package["dependencies"]
    );
    for (name, version) in dependencies {
        assert!(
            version
                .as_str()
                .unwrap()
                .starts_with(|c: char| c.is_ascii_digit()),
            "{name} is not exact: {version}"
        );
        assert_eq!(
            &lock["packages"][format!("node_modules/{name}")]["version"],
            version
        );
    }
}

#[test]
fn site_json_says_what_the_options_say_and_leaves_the_rest_to_site_prepare() {
    assert_eq!(json_file(&render(SITE), "site/site.json"), json!({}));
    let contract = render(
        r#"astroSite = new { title = "Docs"; description = "All of it"; url = "https://docs.example.org/"; home = "docs/start.md"; runtime = "bun"
           sections { new { label = "Guides"; pages { new { path = "docs/guides/*.md" }; new { path = "docs/a.md"; label = "A" } } } } }"#,
    );
    assert_eq!(
        json_file(&contract, "site/site.json"),
        json!({
            "title": "Docs", "description": "All of it", "url": "https://docs.example.org/", "home": "docs/start.md",
            "sections": [{ "label": "Guides", "pages": [{ "path": "docs/guides/*.md" }, { "path": "docs/a.md", "label": "A" }] }],
        })
    );
}

#[test]
fn the_folders_a_build_writes_are_ignored() {
    let contract = render(SITE);
    let ignored: Vec<&str> = content(&contract, "site/.gitignore")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .collect();
    assert_eq!(
        ignored,
        [
            "node_modules/",
            "dist/",
            ".astro/",
            "prepared/",
            "src/content/docs/"
        ]
    );
}

/// A change of the files that adds a style sheet to the site.
const STARLIGHT_SETTING: &str = r#"((base) -> Presets.amendFile(base, "site/site.json", (f) -> (f) { starlight { ["customCss"] = new Listing { "./brand.css" } } })).apply"#;

#[test]
fn a_preset_adds_starlight_settings_and_keeps_what_the_options_say() {
    let contract = try_render("astroSite = new { title = \"Docs\" }", STARLIGHT_SETTING).unwrap();
    assert_eq!(
        json_file(&contract, "site/site.json"),
        json!({ "title": "Docs", "starlight": { "customCss": ["./brand.css"] } })
    );
    assert_eq!(site_paths(&contract), FILES);
}

#[test]
fn node_is_the_default_runtime_and_belongs_to_the_tasks_alone() {
    let contract = render(SITE);
    let tasks = tasks(&contract);
    let node = pinned("node");
    for name in ["site:install", "site:build", "site:preview"] {
        assert_eq!(tasks[name]["tools"], json!({ "node": node }), "{name}");
        assert!(tasks[name]["description"].is_string(), "{name}");
    }
    assert_eq!(tasks["site:install"]["dir"], "site");
    assert_eq!(tasks["site:install"]["run"], "npm ci --ignore-scripts");
    assert_eq!(
        tasks["site:build"]["run"],
        json!([
            "pantheon-scaffold site prepare",
            "cd site && node node_modules/.bin/astro build"
        ])
    );
    assert_eq!(
        tasks["site:preview"]["run"],
        "node node_modules/.bin/astro preview"
    );
    let tools =
        serde_json::to_value(&parse_toml(content(&contract, ".mise.toml"))["tools"]).unwrap();
    assert!(
        tools.get("node").is_none() && tools.get("bun").is_none(),
        "{tools}"
    );
}

#[test]
fn bun_installs_from_the_same_lock_and_runs_astro_itself() {
    let contract = render(BUN);
    let tasks = tasks(&contract);
    let bun = pinned("bun");
    for name in ["site:install", "site:build", "site:preview"] {
        assert_eq!(tasks[name]["tools"], json!({ "bun": bun }), "{name}");
    }
    assert_eq!(
        tasks["site:install"]["run"],
        "bun install --frozen-lockfile --ignore-scripts"
    );
    assert_eq!(
        tasks["site:build"]["run"],
        json!([
            "pantheon-scaffold site prepare",
            "cd site && bun --bun node_modules/.bin/astro build"
        ])
    );
    assert_eq!(
        tasks["site:preview"]["run"],
        "bun --bun node_modules/.bin/astro preview"
    );
    assert_eq!(
        content(&contract, "site/package-lock.json"),
        content(&render(SITE), "site/package-lock.json")
    );
}

#[test]
fn the_pages_workflow_takes_its_tasks_and_folder_from_the_site() {
    let from_site = (
        json!("site:install"),
        json!("site:build"),
        json!("site/dist"),
    );
    let contract = render(SITE);
    assert_eq!(build_of(&contract), from_site);
    assert_eq!(
        actionlint(&[(PAGES_WORKFLOW, content(&contract, PAGES_WORKFLOW))]),
        ""
    );
    let deployed = render(&format!(
        "{SITE}; pages = new {{ deploy = \"push\"; needs {{ \"gate\" }} }}"
    ));
    assert_eq!(build_of(&deployed), from_site);
    let workflow = content(&deployed, PAGES_WORKFLOW);
    assert!(workflow.contains("github.event_name == 'push'") && workflow.contains("gate"));
}

#[test]
fn a_build_task_the_repository_names_wins_with_the_defaults_it_always_had() {
    let own = render(&format!(
        "{SITE}; pages = new {{ buildTask = \"docs\"; installTask = \"setup\" }}"
    ));
    assert_eq!(
        build_of(&own),
        (json!("setup"), json!("docs"), json!("public"))
    );
    let no_install = render(&format!("{SITE}; pages = new {{ buildTask = \"docs\" }}"));
    assert!(!content(&no_install, PAGES_WORKFLOW).contains("INSTALL_TASK"));
}

#[test]
fn the_site_ignores_its_own_folder_and_the_root_gitignore_does_not_repeat_it() {
    assert_eq!(
        content(&render(SITE), ".gitignore"),
        content(&render(""), ".gitignore")
    );
    let deployed = render(&format!("{SITE}; pages = new {{ deploy = \"push\" }}"));
    assert_eq!(
        content(&deployed, ".gitignore"),
        content(&render(""), ".gitignore")
    );
}

#[test]
fn pages_and_mise_can_be_left_out_of_a_repository_with_a_site() {
    let no_pages = render(&format!("{SITE}; without {{ \"pages\" }}"));
    assert_eq!(site_paths(&no_pages), FILES);
    assert!(!paths(&no_pages).contains(&PAGES_WORKFLOW.to_owned()));
    let no_mise = render(&format!("{SITE}; without {{ \"mise\" }}"));
    assert_eq!(site_paths(&no_mise), FILES);
    assert_eq!(build_of(&no_mise).1, json!("site:build"));
}

#[test]
fn the_option_with_its_builtin_left_out_is_an_error() {
    let error = error_of(&format!("{SITE}; without {{ \"astro-site\" }}"));
    assert!(
        error.contains("options.astroSite is set but options.without leaves out \"astro-site\""),
        "{error}"
    );
}

#[test]
fn an_unknown_runtime_is_an_error() {
    let error = error_of("astroSite = new { runtime = \"deno\" }");
    assert!(error.contains("runtime"), "{error}");
}

#[test]
fn renovate_leaves_the_rendered_package_files_alone() {
    let rule = package_rule(&render(&format!("{SITE}; updater = \"renovate\"")));
    for path in ["site/package.json", "site/package-lock.json"] {
        assert!(rule.contains(&path.to_owned()), "{rule:?}");
    }
}

#[test]
fn a_repository_can_take_over_the_two_package_files() {
    let contract = try_render(
        &format!("{SITE}; updater = \"renovate\""),
        r##"((base) ->
            let (own = List("site/package.json", "site/package-lock.json"))
            let (taken = own.fold(base, (files, path) -> Presets.amendFile(files, path, (f) -> (f) { `class` = "external" })))
            Presets.amendFile(taken, ".github/renovate.json5", (f) -> (f) {
              content = f.content.replaceAll(Regex(#",\s+"site/package(-lock)?\.json""#), "")
            })).apply"##,
    )
    .unwrap();
    for path in ["site/package.json", "site/package-lock.json"] {
        assert_eq!(file(&contract, path)["class"], "external");
    }
    assert!(
        !package_rule(&contract)
            .iter()
            .any(|p| p.starts_with("site/"))
    );
}

#[test]
fn the_biome_hook_step_leaves_the_rendered_files_to_the_scaffold() {
    let with_site = render(&format!("{SITE}; biome = true"));
    let hook = content(&with_site, HK_SHARED);
    for path in FILES.iter().filter(|p| !p.ends_with(".gitignore")) {
        assert!(
            hook.contains(&format!("\"{path}\"")),
            "{path} is not excluded"
        );
    }
    assert!(!content(&render("biome = true"), HK_SHARED).contains("exclude"));
}

#[test]
fn the_markdownlint_tasks_skip_the_installed_packages_and_the_prepared_pages() {
    let seed = |options: &str| content(&render(options), "mise.toml").to_owned();
    let with_site = seed(&format!("{SITE}; markdownlint = true"));
    assert!(
        with_site.contains("markdownlint-cli2 '**/*.md' '#site'"),
        "{with_site}"
    );
    assert!(with_site.contains("markdownlint-cli2 --fix '**/*.md' '#site'"));
    assert!(!seed("markdownlint = true").contains("#site"));
}

#[test]
fn the_telemetry_report_of_a_consumer_without_a_site_does_not_change() {
    let contract = render("telemetry = true");
    for path in paths(&contract) {
        let text = file(&contract, &path)["content"]
            .as_str()
            .unwrap_or_default();
        assert!(!text.contains("astro"), "{path} names the builtin");
    }
}

fn consumer(options: &str) -> tempfile::TempDir {
    let repo = git_repo(&[("README.md", "# Demo\n"), ("docs/a.md", "# A\n")]);
    put(repo.path(), ".scaffold/config.pkl", &config(options, ""));
    repo
}

fn scaffold(repo: &Path, command: &str) -> scaffold_package_tests::cli::Out {
    let package = root().join("pkl");
    run(
        &[
            command,
            ".scaffold/config.pkl",
            "--root",
            &repo.to_string_lossy(),
            "--allow-local-package",
            &package.to_string_lossy(),
        ],
        repo,
    )
}

#[test]
fn check_passes_on_a_site_a_preset_changed() {
    let repo = consumer(SITE);
    put(
        repo.path(),
        ".scaffold/config.pkl",
        &config(SITE, STARLIGHT_SETTING),
    );
    let rendered = scaffold(repo.path(), "render");
    assert_eq!(rendered.code, 0, "{}", rendered.err);
    assert!(get(repo.path(), "site/site.json").contains("./brand.css"));
    let checked = scaffold(repo.path(), "check");
    assert_eq!(checked.code, 0, "{}", checked.err);
}

#[test]
fn an_existing_site_stops_the_render_and_nothing_is_written() {
    let repo = consumer(SITE);
    put(repo.path(), "site/package.json", "{\"name\": \"mine\"}\n");
    let out = scaffold(repo.path(), "render");
    assert_eq!(out.code, 3, "{}", out.err);
    assert!(out.err.contains("site/package.json"), "{}", out.err);
    assert_eq!(
        get(repo.path(), "site/package.json"),
        "{\"name\": \"mine\"}\n"
    );
    assert!(!repo.path().join("site/site.json").exists());
    assert!(!repo.path().join(".mise.toml").exists());
}
