//! The site the `astro-site` builtin renders (#1031, ADR-0097), built for real: packages from npm, the runner of this checkout, and Astro on
//! Node and on Bun. `astro_site.rs` covers what is rendered, with no network.
//!
//! These tests install about 300 npm packages and the tools of a consumer, so they are ignored by a plain run. The `Site builds` job of ci.yml
//! runs them, and so does a person:
//!
//! ```sh
//! cargo build -p scaffold-cli
//! SCAFFOLD_BIN="$PWD/target/debug/pantheon-scaffold" mise x -- \
//!   cargo test -p scaffold-package-tests --test site_builds -- --ignored --test-threads 1
//! ```

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use scaffold_package_tests::package::build_package;
use scaffold_package_tests::pkg::{read, root};
use scaffold_package_tests::repo::{commit_all, get, git, git_repo, put, temp_dir, write_script};
use scaffold_package_tests::serve::serve_folder;
use sha2::{Digest, Sha256};

const RUNNER_TOOL: &str = "github:pantheon-org/pantheon-scaffold";
const ASSETS: &str = "pkl/Builtins/astro-site/assets";
const OLDER: &str = "pkl/Builtins/astro-site/tests/older";

/// The Markdown of the test repository: nothing in it is written for Astro.
const PAGES: &[(&str, &str)] = &[
    ("README.md", "# Demo\n\nSee [Start](docs/start.md).\n"),
    (
        "docs/start.md",
        "# Start here\n\nRead [the second step](guides/set-up.md#second-step) or [the licence](../LICENSE).\n",
    ),
    (
        "docs/guides/set-up.md",
        "# Set up\n\n## Second step\n\nBack to [the start](../start.md).\n",
    ),
    ("LICENSE", "MIT\n"),
];

/// A repository with a site, and a folder of programs that go first on the `PATH`.
struct Site {
    repo: tempfile::TempDir,
    bin: tempfile::TempDir,
}

#[derive(Debug)]
struct Ran {
    ok: bool,
    /// stdout, then stderr.
    text: String,
}

impl Ran {
    fn expect_ok(self, what: &str) -> String {
        assert!(self.ok, "{what} failed:\n{}", self.text);
        self.text
    }
}

/// The runner under test.
fn runner() -> PathBuf {
    let path = std::env::var_os("SCAFFOLD_BIN").map(PathBuf::from);
    path.filter(|p| p.is_absolute()).expect(
        "SCAFFOLD_BIN is the absolute path of the runner: SCAFFOLD_BIN=\"$PWD/target/debug/pantheon-scaffold\"",
    )
}

/// The version Tools.pkl pins for `tool`.
fn pinned(tool: &str) -> String {
    let start = format!("const {tool}: String = \"");
    let text = read("pkl/Tools.pkl");
    let line = text.lines().find_map(|l| l.strip_prefix(&start));
    line.expect("Tools.pkl pins the tool")
        .trim_end_matches('"')
        .to_owned()
}

/// The `PATH` with `first` in front.
fn path_with(first: &Path) -> OsString {
    let rest = std::env::var_os("PATH").unwrap_or_default();
    let all = std::iter::once(first.to_owned()).chain(std::env::split_paths(&rest));
    std::env::join_paths(all).expect("a PATH")
}

/// A config that takes the package from `package` (a folder, or a package URI up to its `#`) with these options.
fn config(package: &str, options: &str) -> String {
    format!(
        "amends \"{package}/Config.pkl\"\nimport \"{package}/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; releaseAutomerge = \"variable\"; {options} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\n\
         files {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options)\n\
           ...Builtins.miseFiles(options); ...Builtins.hkFiles(options) }}\n"
    )
}

impl Site {
    fn new(config: &str) -> Self {
        let site = Self {
            repo: git_repo(PAGES),
            bin: temp_dir(),
        };
        std::os::unix::fs::symlink(runner(), site.bin.path().join("pantheon-scaffold")).unwrap();
        put(site.root(), ".scaffold/config.pkl", config);
        site
    }

    /// A repository rendered from the package in this checkout, and committed.
    fn rendered(options: &str) -> Self {
        let package = format!("file://{}", root().join("pkl").to_string_lossy());
        let site = Self::new(&config(
            &package,
            &format!("runnerVersion = \"0.1.9\"; {options}"),
        ));
        site.scaffold("render").expect_ok("render");
        commit_all(site.root(), "chore: render");
        site
    }

    fn root(&self) -> &Path {
        self.repo.path()
    }

    fn run(&self, program: &str, args: &[&str]) -> Ran {
        let output = Command::new(program)
            .args(args)
            .current_dir(self.root())
            .env("PATH", path_with(self.bin.path()))
            .env("GITHUB_REPOSITORY", "example-org/demo")
            .env("MISE_TRUSTED_CONFIG_PATHS", self.root())
            .env("MISE_YES", "1")
            // The runner is the one of this checkout, and only the tools a test names are installed.
            .env("MISE_DISABLE_TOOLS", RUNNER_TOOL)
            .env("MISE_LOCKFILE", "0")
            .env("MISE_TASK_RUN_AUTO_INSTALL", "false")
            .output()
            .unwrap_or_else(|e| panic!("{program}: {e}"));
        Ran {
            ok: output.status.success(),
            text: format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        }
    }

    /// `render` or `check`, with the package in this checkout allowed.
    fn scaffold(&self, command: &str) -> Ran {
        let package = root().join("pkl");
        self.run(
            "pantheon-scaffold",
            &[command, "--allow-local-package", &package.to_string_lossy()],
        )
    }

    fn install(&self, runtime: &str) {
        let tool = format!("{runtime}@{}", pinned(runtime));
        self.run("mise", &["install", &tool])
            .expect_ok("mise install");
        self.task("site:install").expect_ok("site:install");
    }

    fn task(&self, name: &str) -> Ran {
        self.run("mise", &["run", name])
    }

    fn built(&self, page: &str) -> String {
        get(self.root(), &format!("site/dist/{page}"))
    }
}

/// Builds the site on `runtime`, looks at the result, then breaks an anchor.
fn builds_on(runtime: &str) {
    let site = Site::rendered(&format!("astroSite = new {{ runtime = \"{runtime}\" }}"));
    put(
        site.root(),
        "docs/rules.md",
        "# Rules\n\n---\n\nThe first section.\n\n---\n\nThe second section.\n",
    );
    commit_all(site.root(), "docs: add a page with rules");
    site.install(runtime);
    site.task("site:build").expect_ok("site:build");
    let rules = site.built("rules/index.html");
    assert!(
        rules.contains("The first section.") && rules.contains("The second section."),
        "the text between two rules is gone"
    );

    let start = site.built("start/index.html");
    assert!(
        start.contains("href=\"/demo/guides/set-up/#second-step\""),
        "a link to a published page"
    );
    assert!(
        start.contains("href=\"https://github.com/example-org/demo/blob/main/LICENSE\""),
        "a link to a file that is not published"
    );
    let home = site.built("index.html");
    for page in ["/demo/start/", "/demo/guides/set-up/"] {
        assert!(
            home.contains(&format!("href=\"{page}\"")),
            "{page} is not in the menu"
        );
    }
    assert!(home.contains("site-search"), "the page has no search box");
    assert!(
        site.root().join("site/dist/pagefind/pagefind.js").is_file(),
        "no search index"
    );

    // The install and the build change nothing git sees, the lock file included, and nothing the scaffold owns.
    assert_eq!(git(site.root(), &["status", "--porcelain"]).trim(), "");
    site.scaffold("check").expect_ok("check after a build");

    put(
        site.root(),
        "docs/start.md",
        "# Start here\n\n[Gone](guides/set-up.md#no-such-heading)\n",
    );
    let broken = site.task("site:build");
    assert!(!broken.ok, "a link to a missing anchor was published");
    assert!(broken.text.contains("no-such-heading"), "{}", broken.text);
}

#[test]
#[ignore = "installs npm packages: the Site builds job of ci.yml runs it"]
fn a_repository_of_markdown_builds_on_node() {
    builds_on("node");
}

#[test]
#[ignore = "installs npm packages: the Site builds job of ci.yml runs it"]
fn a_repository_of_markdown_builds_on_bun() {
    builds_on("bun");
}

#[test]
#[ignore = "installs npm packages: the Site builds job of ci.yml runs it"]
fn the_linting_builtins_pass_with_a_built_site() {
    for (options, own) in [
        (
            "biome = true",
            // The other files the scaffold renders are left to the repository: Biome reads the site, and its own settings.
            (
                "biome.json",
                "{ \"files\": { \"includes\": [\"**\", \"!.github\", \"!.claude\", \"!.scaffold\"] } }\n",
            ),
        ),
        (
            "markdownlint = true",
            (".markdownlint.yaml", "default: false\n"),
        ),
    ] {
        let site = Site::rendered(&format!("{options}; astroSite = new {{}}"));
        put(site.root(), own.0, own.1);
        commit_all(site.root(), "chore: configure the linter");
        site.install("node");
        site.task("site:build").expect_ok("site:build");
        site.run("mise", &["install", "--include-lazy"])
            .expect_ok("mise install");
        // `lint` reads the whole folder, and the hook step reads every tracked file.
        site.task("lint")
            .expect_ok(&format!("{options}: mise run lint"));
        let step = options.split(' ').next().unwrap();
        for scan in [
            &["hk", "check", "--all", "--step", step][..],
            &["agnix", "."],
            &[
                "betterleaks",
                "dir",
                "site",
                "--no-banner",
                "--redact",
                "--config",
                ".github/betterleaks.toml",
            ],
        ] {
            let args: Vec<&str> = ["x", "--"].iter().chain(scan).copied().collect();
            site.run("mise", &args).expect_ok(&scan.join(" "));
        }
    }
}

/// The package of this checkout as `version`, built into `out`; `older` gives it the previous versions of Astro and Starlight.
fn package_at(version: &str, older: bool, out: &Path) {
    let work = temp_dir();
    let source = work.path().join("pkl");
    let copied = Command::new("cp")
        .arg("-R")
        .arg(root().join("pkl"))
        .arg(&source)
        .status();
    assert!(copied.is_ok_and(|s| s.success()), "the package is copied");
    let project = source.join("PklProject");
    let text = std::fs::read_to_string(&project).unwrap();
    let line = text
        .lines()
        .find(|l| l.contains("x-release-please-version"))
        .expect("the version line");
    std::fs::write(
        &project,
        text.replace(line, &format!("  version = \"{version}\"")),
    )
    .unwrap();
    if older {
        for name in ["package.json", "package-lock.json"] {
            let to = work.path().join(ASSETS).join(name);
            std::fs::copy(root().join(format!("{OLDER}-{name}")), to).unwrap();
        }
    }
    build_package(&source, out);
}

/// The package URI of `version`, up to its `#`, with the checksum of the metadata in `out`.
fn package_uri(version: &str, out: &Path) -> String {
    format!(
        "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{version}/pantheon-scaffold@{version}::sha256:{}#",
        checksum(version, out)
    )
}

fn checksum(version: &str, out: &Path) -> String {
    let metadata = std::fs::read(out.join(format!("pantheon-scaffold@{version}"))).unwrap();
    Sha256::digest(&metadata)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `upgrade` between two packages that are not published. pkl, the runner and both packages are real, and a local server stands in for GitHub.
/// The attestation, `mise install` and `mise lock` are stubs, because an unpublished version has none of what they ask for.
#[test]
#[ignore = "installs npm packages: the Site builds job of ci.yml runs it"]
fn an_upgrade_moves_the_package_versions_and_the_site_still_builds() {
    let (from, to) = ("0.0.1", "0.0.2");
    let served = temp_dir();
    package_at(from, true, served.path());
    package_at(to, false, served.path());
    let checksums = format!("{}  pantheon-scaffold@{to}\n", checksum(to, served.path()));
    std::fs::write(served.path().join("checksums.txt"), checksums).unwrap();
    let server = format!("http://localhost:{}", serve_folder(served.path()).port);

    let site = Site::new(&config(
        &package_uri(from, served.path()),
        "astroSite = new {}",
    ));
    // The runner lets pkl read `https:`; the server that stands in for GitHub is `http:`.
    let pkl = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join("pkl"))
        .find(|p| p.is_file())
        .expect("pkl is on the PATH");
    write_script(
        &site.bin.path().join("pkl"),
        &format!(
            "#!/bin/sh\ncommand=\"$1\"\nshift\nfor arg; do\n  case \"$arg\" in package:,*) arg=\"http:,$arg\" ;; esac\n  set -- \"$@\" \"$arg\"\n  shift\ndone\nexec \"{}\" \"$command\" --http-rewrite https://github.com/={server}/ --cache-dir \"{}\" \"$@\"\n",
            pkl.display(),
            served.path().join("cache").display()
        ),
    );
    site.run("pantheon-scaffold", &["render"])
        .expect_ok("the first render");
    commit_all(site.root(), "chore: render");
    let current = read(&format!("{ASSETS}/package.json"));
    assert_ne!(
        get(site.root(), "site/package.json"),
        current,
        "it starts from the older versions"
    );
    site.install("node");
    site.task("site:build")
        .expect_ok("site:build with the older versions");

    let stubs = temp_dir();
    write_script(&stubs.path().join("gh"), "#!/bin/sh\nexit 0\n");
    write_script(
        &stubs.path().join("mise"),
        "#!/bin/sh\n[ \"$1\" = x ] || exit 0\nshift 2\nexec \"$@\"\n",
    );
    let upgraded = Command::new(site.bin.path().join("pantheon-scaffold"))
        .args(["upgrade", to])
        .current_dir(site.root())
        .env("PANTHEON_SCAFFOLD_RELEASE_BASE", &server)
        .env(
            "PATH",
            std::env::join_paths(
                std::iter::once(stubs.path().to_owned())
                    .chain(std::env::split_paths(&path_with(site.bin.path()))),
            )
            .unwrap(),
        )
        .output()
        .unwrap();
    assert!(
        upgraded.status.success(),
        "upgrade failed:\n{}{}",
        String::from_utf8_lossy(&upgraded.stdout),
        String::from_utf8_lossy(&upgraded.stderr)
    );
    assert_eq!(get(site.root(), "site/package.json"), current);
    assert_eq!(
        get(site.root(), "site/package-lock.json"),
        read(&format!("{ASSETS}/package-lock.json"))
    );
    site.run("pantheon-scaffold", &["check"])
        .expect_ok("check after the upgrade");
    site.task("site:install")
        .expect_ok("site:install after the upgrade");
    site.task("site:build")
        .expect_ok("site:build after the upgrade");
}
