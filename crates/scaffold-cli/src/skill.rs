//! `pantheon-scaffold skill`: the `migrate-repository` skill, carried by the runner.
//!
//! A migration starts in a repository with no scaffold files, so the skill that guides it cannot come from a rendered
//! Builtin. The build embeds it (see `build.rs`); this command prints it, lists it or writes it where an agent looks.

use pahdk_install::{
    agents::{AgentConfig, all, by_name, slugs},
    env::Environment,
    install::{InstallMode, install_skill, resolve_target_dir},
};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/embedded_skill.rs"));

const USAGE: &str = "usage: pantheon-scaffold skill [--list | --file <path> | --write <dir> | --install [--agent <slug>]... [--global] [--dry-run]]
  (no option)     print SKILL.md
  --list          list the skill's files, one per line
  --file <path>   print one file of the skill, such as references/classify-drift.md
  --write <dir>   write the skill to <dir>/migrate-repository/, replacing files of the same name and deleting none
  --install       copy the skill into the skills folder of each agent found on this machine (--agent names one instead, and
                  repeats), in this project, or in your home folder with --global; --dry-run lists the folders and writes nothing";

/// The embedded file at `path`, if the skill has one.
fn file(path: &str) -> Option<&'static [u8]> {
    EMBEDDED_SKILL_FILES
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

/// Runs `skill` with the words after it. Exit 0 on success, 2 for a usage error, 1 when a file cannot be written.
pub fn command(args: &[String], cwd: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] => print(out, err, "SKILL.md"),
        ["--list"] => {
            for (name, _) in EMBEDDED_SKILL_FILES {
                let _ = writeln!(out, "{name}");
            }
            0
        }
        ["--file", path] => print(out, err, path),
        ["--write", dir] => write_tree(&cwd.join(dir), out, err),
        ["--install", rest @ ..] => install(rest, cwd, out, err),
        _ => {
            let _ = writeln!(err, "{USAGE}");
            2
        }
    }
}

fn print(out: &mut dyn Write, err: &mut dyn Write, path: &str) -> i32 {
    let Some(bytes) = file(path) else {
        let _ = writeln!(err, "skill: no file {path}; --list names them");
        return 2;
    };
    let _ = out.write_all(bytes);
    0
}

fn write_tree(dir: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let root = dir.join(EMBEDDED_SKILL_NAME);
    for (name, bytes) in EMBEDDED_SKILL_FILES {
        let target = root.join(name);
        let written = target
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&target, bytes));
        if let Err(error) = written {
            let _ = writeln!(err, "skill: writing {}: {error}", target.display());
            return 1;
        }
    }
    let _ = writeln!(
        out,
        "skill: wrote {} files to {}",
        EMBEDDED_SKILL_FILES.len(),
        root.display()
    );
    0
}

/// What `--install` was asked to do.
#[derive(Debug, Default, PartialEq, Eq)]
struct Install<'a> {
    agents: Vec<&'a str>,
    global: bool,
    dry_run: bool,
}

/// Reads the words after `--install`; `None` when one is not an option of it.
fn install_options<'a>(words: &[&'a str]) -> Option<Install<'a>> {
    let mut options = Install::default();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match *word {
            "--agent" => options.agents.push(words.next()?),
            "--global" => options.global = true,
            "--dry-run" => options.dry_run = true,
            _ => return None,
        }
    }
    Some(options)
}

/// The agents to install into: the named ones, or every agent found on this machine. Duplicate folders keep the first agent.
fn pick_agents(
    names: &[&str],
    global: bool,
    env: &Environment,
    exists: &dyn Fn(&Path) -> bool,
) -> Result<Vec<&'static AgentConfig>, String> {
    let mut picked = Vec::new();
    if names.is_empty() {
        picked.extend(
            all()
                .iter()
                .filter(|agent| agent.detect_installed(env, exists)),
        );
    }
    for name in names {
        let agent = by_name(name).ok_or_else(|| {
            format!(
                "skill: no agent {name}; the agents are {}",
                slugs().join(", ")
            )
        })?;
        picked.push(agent);
    }
    let mut folders: Vec<PathBuf> = Vec::new();
    picked.retain(|agent| {
        let folder = resolve_target_dir(agent, global, env, exists);
        let new = !folders.contains(&folder);
        folders.push(folder);
        new
    });
    Ok(picked)
}

/// `--install`: copies the skill into each chosen agent's skills folder, through the dev-kit's installer.
fn install(words: &[&str], cwd: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (Some(options), Ok(mut env)) = (install_options(words), Environment::from_env()) else {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    };
    env.cwd = cwd.to_path_buf();
    install_into(&options, &env, &|path| path.exists(), out, err)
}

fn install_into(
    options: &Install,
    env: &Environment,
    exists: &dyn Fn(&Path) -> bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let agents = match pick_agents(&options.agents, options.global, env, exists) {
        Ok(agents) if !agents.is_empty() => agents,
        Ok(_) => {
            let _ = writeln!(
                err,
                "skill: no agent found on this machine; name one with --agent <slug>"
            );
            return 2;
        }
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 2;
        }
    };
    let staging = match tempfile::tempdir() {
        Ok(staging) => staging,
        Err(error) => {
            let _ = writeln!(err, "skill: no scratch folder: {error}");
            return 1;
        }
    };
    if write_tree(staging.path(), &mut Vec::new(), err) != 0 {
        return 1;
    }
    let source = staging.path().join(EMBEDDED_SKILL_NAME);
    let mut failed = false;
    for agent in agents {
        let folder = resolve_target_dir(agent, options.global, env, exists);
        if options.dry_run {
            let _ = writeln!(
                out,
                "{}: would install to {}",
                agent.name,
                folder.join(EMBEDDED_SKILL_NAME).display()
            );
            continue;
        }
        match install_skill(&source, &folder, InstallMode::Copy) {
            Ok(path) => {
                let _ = writeln!(out, "{}: installed to {}", agent.name, path.display());
            }
            Err(error) => {
                failed = true;
                let _ = writeln!(err, "{}: {error}", agent.name);
            }
        }
    }
    i32::from(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str], cwd: &Path) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = command(&args, cwd, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn with_no_option_it_prints_the_skill() {
        let (code, out, _) = run(&[], Path::new("."));
        assert_eq!(code, 0);
        assert!(out.starts_with("---\nname: migrate-repository\n"));
        assert!(out.contains("## Procedure"));
    }

    #[test]
    fn list_names_every_embedded_file_one_per_line() {
        let (code, out, _) = run(&["--list"], Path::new("."));
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), EMBEDDED_SKILL_FILES.len());
        assert!(lines.contains(&"SKILL.md"));
        assert!(lines.contains(&"references/classify-drift.md"));
        assert!(lines.contains(&"evals/scenario-01/criteria.json"));
    }

    #[test]
    fn file_prints_one_reference() {
        let (code, out, _) = run(&["--file", "references/classify-drift.md"], Path::new("."));
        assert_eq!(code, 0);
        assert!(out.starts_with("# Sorting a drifted file"));
    }

    #[test]
    fn an_unknown_file_is_a_usage_error_that_points_at_list() {
        let (code, out, err) = run(&["--file", "nope.md"], Path::new("."));
        assert_eq!(code, 2);
        assert_eq!(out, "");
        assert_eq!(err, "skill: no file nope.md; --list names them\n");
    }

    #[test]
    fn anything_else_prints_the_usage_and_exits_2() {
        for args in [&["--nope"][..], &["--file"], &["--write"], &["--list", "x"]] {
            let (code, out, err) = run(args, Path::new("."));
            assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
            assert!(
                err.starts_with("usage: pantheon-scaffold skill"),
                "{args:?}"
            );
        }
    }

    #[test]
    fn write_puts_every_file_under_the_skill_name_and_says_how_many() {
        let dir = tempfile::tempdir().unwrap();
        let (code, out, _) = run(&["--write", "agents"], dir.path());
        assert_eq!(code, 0);
        let root = dir.path().join("agents/migrate-repository");
        for (name, bytes) in EMBEDDED_SKILL_FILES {
            assert_eq!(&fs::read(root.join(name)).unwrap(), bytes, "{name}");
        }
        assert_eq!(
            out,
            format!(
                "skill: wrote {} files to {}\n",
                EMBEDDED_SKILL_FILES.len(),
                root.display()
            )
        );
    }

    #[test]
    fn write_replaces_a_file_of_the_same_name_and_deletes_none() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("migrate-repository");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("SKILL.md"), "old").unwrap();
        fs::write(root.join("mine.md"), "mine").unwrap();
        let (code, _, _) = run(&["--write", "."], dir.path());
        assert_eq!(code, 0);
        assert_eq!(
            fs::read(root.join("SKILL.md")).unwrap(),
            file("SKILL.md").unwrap()
        );
        assert_eq!(fs::read_to_string(root.join("mine.md")).unwrap(), "mine");
    }

    #[test]
    fn write_reports_a_destination_it_cannot_use() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("blocked"), "a file, not a folder").unwrap();
        let (code, out, err) = run(&["--write", "blocked"], dir.path());
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(err.starts_with("skill: writing "), "{err}");
    }

    fn words(text: &str) -> Vec<&str> {
        text.split_whitespace().collect()
    }

    #[test]
    fn install_options_read_agents_global_and_dry_run() {
        let options = install_options(&words(
            "--agent claude-code --global --agent codex --dry-run",
        ))
        .unwrap();
        assert_eq!(options.agents, ["claude-code", "codex"]);
        assert!(options.global && options.dry_run);
        assert_eq!(install_options(&[]).unwrap(), Install::default());
    }

    #[test]
    fn install_options_refuse_an_unknown_word_and_a_missing_slug() {
        assert!(install_options(&words("--nope")).is_none());
        assert!(install_options(&words("--agent")).is_none());
    }

    fn sandbox() -> (tempfile::TempDir, Environment) {
        let dir = tempfile::tempdir().unwrap();
        let env = Environment::resolve(
            dir.path().join("home"),
            dir.path().join("project"),
            None,
            None,
            None,
        );
        (dir, env)
    }

    #[test]
    fn a_named_agent_gets_a_copy_in_its_project_skills_folder() {
        let (_dir, env) = sandbox();
        let options = Install {
            agents: vec!["claude-code"],
            ..Install::default()
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            install_into(&options, &env, &|p| p.exists(), &mut out, &mut err),
            0
        );
        let skill = env
            .cwd
            .join(by_name("claude-code").unwrap().skills_dir)
            .join("migrate-repository");
        assert_eq!(
            fs::read(skill.join("SKILL.md")).unwrap(),
            file("SKILL.md").unwrap()
        );
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("claude-code: installed to {}\n", skill.display())
        );
        assert!(err.is_empty());
    }

    #[test]
    fn global_installs_into_the_home_folder_and_dry_run_writes_nothing() {
        let (_dir, env) = sandbox();
        let options = Install {
            agents: vec!["claude-code"],
            global: true,
            dry_run: true,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            install_into(&options, &env, &|p| p.exists(), &mut out, &mut err),
            0
        );
        let folder = env.claude_home.join("skills").join("migrate-repository");
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("claude-code: would install to {}\n", folder.display())
        );
        assert!(!env.claude_home.exists() && !env.cwd.exists());
    }

    #[test]
    fn without_agents_it_installs_for_those_found_and_says_when_none_is() {
        let (_dir, env) = sandbox();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let none = Install::default();
        assert_eq!(install_into(&none, &env, &|_| false, &mut out, &mut err), 2);
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "skill: no agent found on this machine; name one with --agent <slug>\n"
        );
        fs::create_dir_all(&env.claude_home).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            install_into(&none, &env, &|p| p.exists(), &mut out, &mut err),
            0
        );
        assert!(
            String::from_utf8(out)
                .unwrap()
                .starts_with("claude-code: installed to ")
        );
    }

    #[test]
    fn an_unknown_agent_is_a_usage_error_naming_the_known_ones() {
        let (_dir, env) = sandbox();
        let options = Install {
            agents: vec!["nope"],
            ..Install::default()
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            install_into(&options, &env, &|p| p.exists(), &mut out, &mut err),
            2
        );
        let err = String::from_utf8(err).unwrap();
        assert!(
            err.starts_with("skill: no agent nope; the agents are "),
            "{err}"
        );
        assert!(err.contains("claude-code"));
    }

    #[test]
    fn agents_that_share_a_skills_folder_install_once() {
        let (_dir, env) = sandbox();
        let first = all()[0].name;
        let same: Vec<&str> = all()
            .iter()
            .filter(|a| a.skills_dir == all()[0].skills_dir)
            .map(|a| a.name)
            .collect();
        assert!(
            same.len() > 1,
            "{first} shares its folder with another agent"
        );
        let picked = pick_agents(&same, false, &env, &|p| p.exists()).unwrap();
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].name, first);
    }

    #[test]
    fn install_through_the_command_rejects_a_bad_option() {
        let (code, out, err) = run(&["--install", "--nope"], Path::new("."));
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.starts_with("usage: pantheon-scaffold skill"));
    }

    #[test]
    fn install_through_the_command_reaches_the_installer() {
        let (code, out, err) = run(&["--install", "--agent", "nope"], Path::new("."));
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.starts_with("skill: no agent nope"), "{err}");
    }

    #[test]
    fn install_reports_an_agent_folder_it_cannot_write() {
        let (_dir, env) = sandbox();
        let blocked = env.cwd.join(by_name("claude-code").unwrap().skills_dir);
        fs::create_dir_all(blocked.parent().unwrap()).unwrap();
        fs::write(&blocked, "a file, not a folder").unwrap();
        let options = Install {
            agents: vec!["claude-code"],
            ..Install::default()
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            install_into(&options, &env, &|p| p.exists(), &mut out, &mut err),
            1
        );
        assert!(out.is_empty());
        assert!(String::from_utf8(err).unwrap().starts_with("claude-code: "));
    }
}
