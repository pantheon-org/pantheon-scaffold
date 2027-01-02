//! `migrate`: bring an existing repository under the scaffold.

use std::path::{Path, PathBuf};

use scaffold_core::relocate::NEW_CONFIG;

use super::adopt::{Prepared, evaluate_text, in_scratch, prepare, write_new};
use super::builtins::read_catalog;
use super::migrate_json;
use super::telemetry::show_first_report;
use super::{EXIT_OK, EXIT_REFUSED, EXIT_USAGE, Env, Flags, Io, say_settings_hint};

struct Migration {
    flags: Flags,
    shadowing: Option<String>,
    text: String,
    contract: scaffold_core::contract::Contract,
    package_version: Option<String>,
    request: scaffold_core::init::InitOptions,
    package: scaffold_core::init::Package,
    report: scaffold_core::migrate::Report,
    resolved: scaffold_core::migrate::Resolved,
    accepted: Vec<String>,
    presets: Vec<scaffold_core::migrate::PresetFile>,
    moved: Option<scaffold_core::renovate_move::Move>,
    /// The files the replaced files named and nothing that stays does (#536), deleted by `--remove-orphans --write`.
    orphans: Vec<scaffold_core::orphans::Orphan>,
    counts: String,
}

fn print_migration_report(report: &scaffold_core::migrate::Report, io: &mut Io) -> String {
    use scaffold_core::migrate::Class;
    for (to, from) in &report.moved {
        io.say(&format!("{:<10} {from} -> {to}", "move"));
    }
    for entry in &report.entries {
        io.say(&format!("{:<10} {}", entry.class.label(), entry.path));
        if entry.class == Class::Drifted {
            io.say("           what differs, yours against the scaffold's file:");
            for line in &entry.explanation {
                io.say(&format!("             - {line}"));
            }
            io.say(&format!(
                "           --keep {}: your file stays, as a Preset, and no longer follows the scaffold",
                entry.path
            ));
            io.say(&format!(
                "           --overwrite {}: the scaffold's file replaces yours; git must hold yours",
                entry.path
            ));
        }
        if entry.text_differs {
            io.say("           equal as YAML, different text: --write replaces it with the render's text");
        }
    }
    format!(
        "{} identical, {} drifted, {} new, {} per-repo",
        report.count(Class::Identical),
        report.count(Class::Drifted),
        report.count(Class::New),
        report.count(Class::PerRepo)
    )
}

/// One `orphaned` line per file a replaced file leaves behind, and how to delete them.
fn print_orphans(orphans: &[scaffold_core::orphans::Orphan], remove: bool, io: &mut Io) {
    for orphan in orphans {
        io.say(&format!(
            "orphaned   {}: named by {}, which the scaffold's file replaces, and by nothing that stays",
            orphan.path, orphan.used_by
        ));
    }
    if orphans.is_empty() {
        return;
    }
    io.say(&if remove {
        format!(
            "           --remove-orphans: --write deletes the {} orphaned file(s); git must hold them",
            orphans.len()
        )
    } else {
        format!(
            "           --remove-orphans with --write deletes the {} orphaned file(s); git must hold them",
            orphans.len()
        )
    });
}

/// Under a `preset` line, what the kept file has beyond the scaffold's (#543), so a policy worth sharing is filed rather than left
/// in one repository's Preset.
fn print_additions(preset: &scaffold_core::migrate::PresetFile, io: &mut Io) {
    if preset.adds.is_empty() {
        io.say(&format!(
            "           adds nothing beyond the scaffold's file: --overwrite {} would lose nothing of yours",
            preset.target
        ));
        return;
    }
    io.say("           adds beyond the scaffold's file:");
    for line in &preset.adds {
        io.say(&format!("             - {line}"));
    }
    io.say("           an addition other repositories would want belongs in pantheon-scaffold: file an issue (migrate-repository skill, \"Findings to feed back\")");
}

fn renovate_preset_path(
    root: &Path,
    presets: &[scaffold_core::migrate::PresetFile],
) -> Result<String, String> {
    (1..100)
        .map(|n| match n {
            1 => "presets/renovate.pkl".to_owned(),
            n => format!("presets/renovate-{n}.pkl"),
        })
        .find(|path| {
            !presets.iter().any(|p| &p.path == path) && !root.join(".scaffold").join(path).exists()
        })
        .ok_or_else(|| "there are too many Presets named renovate".to_owned())
}

fn verify_renovate_move(
    contract: &scaffold_core::contract::Contract,
    plan: &scaffold_core::renovate_move::Move,
) -> Result<(), String> {
    use scaffold_core::renovate_move::RENDERED;
    // The same proof for the Renovate move: every rule and setting of the old file must be in the rendered one.
    let file = contract
        .files
        .iter()
        .find(|f| f.path == RENDERED)
        .ok_or_else(|| {
            format!(
                "{RENDERED} is not rendered, so the rules of {} have nowhere to go; nothing was written",
                plan.source
            )
        })?;
    let rendered =
        scaffold_core::render::final_content(file, &contract.pins).map_err(|e| e.to_string())?;
    plan.verify(&rendered).map_err(|e| e.to_string())
}

impl Migration {
    fn resolve(&mut self, io: &mut Io) -> Result<Option<i32>, String> {
        use scaffold_core::init::module_address;
        use scaffold_core::migrate::{Bulk, Choices, verbatim_presets_of};
        let choices = Choices {
            keep: self.flags.keep.clone(),
            overwrite: self.flags.overwrite.clone(),
            bulk: if self.flags.as_presets {
                Some(Bulk::Keep)
            } else if self.flags.accept_builtins {
                Some(Bulk::Overwrite)
            } else {
                None
            },
        };
        let resolved = match self.report.resolve(&choices) {
            Ok(resolved) => resolved,
            Err(e) => {
                io.complain(&e.to_string());
                return Ok(Some(EXIT_USAGE));
            }
        };
        self.accepted = if !resolved.overwrite.is_empty() || self.flags.accept_builtins {
            let paths: Vec<&str> = resolved.overwrite.iter().map(String::as_str).collect();
            match accept_drifted(&self.flags, &self.report, &paths, io) {
                Ok(paths) => paths,
                Err(code) => return Ok(Some(code)),
            }
        } else {
            Vec::new()
        };
        if !resolved.keep.is_empty() || !resolved.undecided.is_empty() {
            if !resolved.undecided.is_empty() {
                return self.undecided(&resolved, io);
            }
            let genfile_import =
                module_address(&self.package, "GenFiles.pkl").map_err(|e| e.to_string())?;
            self.presets = verbatim_presets_of(
                &self.report,
                &self.flags.root,
                &genfile_import,
                &resolved.keep,
            )
            .map_err(|e| e.to_string())?;
        }
        self.resolved = resolved;
        Ok(None)
    }

    fn undecided(
        &mut self,
        resolved: &scaffold_core::migrate::Resolved,
        io: &mut Io,
    ) -> Result<Option<i32>, String> {
        if self.flags.write {
            let lines: Vec<String> = resolved
                .undecided
                .iter()
                .map(|path| format!("  {path}"))
                .collect();
            io.complain(&format!(
                "refused: {} drifted file(s) have no choice and would be lost, nothing was written:\n{}\nChoose for each one: --keep <path> keeps it as a Preset, --overwrite <path> replaces it with the Builtins' file (git must hold the old one).\nOr choose for all of them: --as-presets keeps each one, --accept-builtins replaces each.",
                resolved.undecided.len(),
                lines.join("\n")
            ));
            return Ok(Some(EXIT_REFUSED));
        }
        // A dry run that has not chosen yet shows what replacing the unchosen files would leave behind.
        let mut replaced: std::collections::BTreeSet<String> =
            resolved.undecided.iter().cloned().collect();
        replaced.extend(resolved.overwrite.iter().cloned());
        self.orphans = self.find_orphans(&replaced)?;
        print_orphans(&self.orphans, self.flags.remove_orphans, io);
        io.say(&format!(
            "migrate: {}. Nothing was written. --write is refused while a drifted file has no choice; --keep <path> or --overwrite <path> chooses for one file, --as-presets keeps every unchosen one as a Preset and --accept-builtins replaces every unchosen one with the Builtins' file.",
            self.counts
        ));
        Ok(Some(EXIT_OK))
    }

    /// The files the `replaced` ones name and nothing that stays after the write does (#536). What stays is every rendered file,
    /// except a seed the repository already has, which keeps its own text, and every file of the repository's own. A file the write
    /// moves is read at the path it has now, and is never an orphan there.
    fn find_orphans(
        &self,
        replaced: &std::collections::BTreeSet<String>,
    ) -> Result<Vec<scaffold_core::orphans::Orphan>, String> {
        use scaffold_core::contract::FileClass;
        use scaffold_core::migrate::Class;
        use scaffold_core::orphans::{Text, find};
        let read = |path: &str| {
            std::fs::read(self.flags.root.join(self.report.held_at(path)))
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .map(|text| Text::new(path, &text))
        };
        let old: Vec<Text> = replaced.iter().filter_map(|path| read(path)).collect();
        if old.is_empty() {
            return Ok(Vec::new());
        }
        let theirs: std::collections::BTreeSet<&str> = self
            .report
            .entries
            .iter()
            .filter(|e| matches!(e.class, Class::PerRepo | Class::SeedKept | Class::External))
            .map(|e| e.path.as_str())
            .collect();
        let rendered = self
            .contract
            .files
            .iter()
            .filter(|f| f.class != FileClass::External && !theirs.contains(f.path.as_str()))
            .map(|f| {
                scaffold_core::render::final_content(f, &self.contract.pins)
                    .map(|text| Text::new(&f.path, &text))
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let own: Vec<Text> = theirs.iter().filter_map(|path| read(path)).collect();
        let mut orphans = find(&self.flags.root, &old, &rendered, &own);
        orphans.retain(|o| !self.report.moved.values().any(|from| *from == o.path));
        Ok(orphans)
    }

    /// `--remove-orphans --write`: git must hold every orphan, or nothing is written. Returns the exit code when it refuses.
    fn guard_orphans(&self, io: &mut Io) -> Option<i32> {
        if !(self.flags.write && self.flags.remove_orphans) || self.orphans.is_empty() {
            return None;
        }
        let paths: Vec<&str> = self.orphans.iter().map(|o| o.path.as_str()).collect();
        let reasons = scaffold_core::guard::delete_guard(&self.flags.root, &paths);
        if reasons.is_empty() {
            return None;
        }
        io.complain(&format!(
            "refused: --remove-orphans needs git to hold what it deletes, nothing was written:\n  {}",
            reasons.join("\n  ")
        ));
        Some(EXIT_REFUSED)
    }

    /// Last, after every other write, so a failed write leaves the orphans where they were. Git holds them.
    fn delete_orphans(&self, io: &mut Io) -> Result<(), String> {
        if !self.flags.remove_orphans {
            return Ok(());
        }
        for orphan in &self.orphans {
            std::fs::remove_file(self.flags.root.join(&orphan.path))
                .map_err(|e| format!("{} could not be deleted: {e}", orphan.path))?;
            io.say(&format!(
                "deleted    {}: orphaned by {}",
                orphan.path, orphan.used_by
            ));
        }
        Ok(())
    }

    fn move_renovate(&mut self) -> Result<(), String> {
        use scaffold_core::init::module_address;
        use scaffold_core::renovate_move;
        let Some(source) = &self.shadowing else {
            return Ok(());
        };
        let genfile_import =
            module_address(&self.package, "GenFiles.pkl").map_err(|e| e.to_string())?;
        let presets_import =
            module_address(&self.package, "Presets.pkl").map_err(|e| e.to_string())?;
        let path = renovate_preset_path(&self.flags.root, &self.presets)?;
        let plan = renovate_move::plan(
            &self.flags.root,
            source,
            &path,
            &genfile_import,
            &presets_import,
        )
        .map_err(|e| e.to_string())?;
        self.presets.push(plan.preset.clone());
        self.moved = Some(plan);
        Ok(())
    }

    fn apply_presets(&mut self, io: &mut Io) -> Result<(), String> {
        use scaffold_core::init::config_text_with;
        use scaffold_core::migrate::classify;
        use scaffold_core::renovate_move;
        if self.presets.is_empty() {
            return Ok(());
        }
        let paths: Vec<String> = self.presets.iter().map(|p| p.path.clone()).collect();
        self.text =
            config_text_with(&self.request, &self.package, &paths).map_err(|e| e.to_string())?;
        let beside: Vec<(String, String)> = self
            .presets
            .iter()
            .map(|p| (p.path.clone(), p.text.clone()))
            .collect();
        self.contract = evaluate_text(&self.text, &beside, &self.flags)?;
        // The proof that a Preset keeps its file: with the Presets applied, nothing may be left that differs.
        self.report = classify(&self.contract, &self.flags.root).map_err(|e| e.to_string())?;
        self.report
            .entries
            .retain(|e| Some(&e.path) != self.shadowing.as_ref());
        let not_kept: Vec<_> = self
            .report
            .drifted()
            .into_iter()
            .filter(|e| self.resolved.keep.contains(&e.path))
            .collect();
        if !not_kept.is_empty() {
            let lines: Vec<String> = not_kept.iter().map(|e| format!("  {}", e.path)).collect();
            return Err(format!(
                "the Presets do not reproduce {} file(s), so nothing was written:\n{}",
                lines.len(),
                lines.join("\n")
            ));
        }
        if let Some(plan) = &self.moved {
            verify_renovate_move(&self.contract, plan)?;
        }
        for preset in self
            .presets
            .iter()
            .filter(|p| self.moved.as_ref().is_none_or(|m| m.preset.path != p.path))
        {
            io.say(&format!(
                "preset     {}  keeps {}",
                preset.path, preset.target
            ));
            print_additions(preset, io);
        }
        if let Some(plan) = &self.moved {
            io.say(&format!(
                "move       {}  Renovate reads it before {}, so the scaffold's rules would never apply; {} adds its rules to {} and --write deletes it",
                plan.source,
                renovate_move::RENDERED,
                plan.preset.path,
                renovate_move::RENDERED
            ));
            for line in &plan.carried {
                io.say(&format!("           carried: {line}"));
            }
            for line in &plan.left_out {
                io.say(&format!("           left out: {line}"));
            }
        }
        Ok(())
    }

    fn apply_options(
        &self,
        dry_run: bool,
        presets: std::collections::BTreeMap<String, String>,
    ) -> scaffold_core::apply::Options {
        scaffold_core::apply::Options {
            dry_run,
            package_version: self.package_version.clone(),
            adopt: self.report.adopt_overwriting(&self.resolved.overwrite),
            presets,
            ..scaffold_core::apply::Options::default()
        }
    }

    fn kept_suffix(&self) -> String {
        if self.presets.is_empty() {
            String::new()
        } else {
            format!(", {} Preset(s)", self.presets.len())
        }
    }

    fn delete_moved(&self, io: &mut Io) -> Result<(), String> {
        use scaffold_core::renovate_move::RENDERED;
        let Some(plan) = &self.moved else {
            return Ok(());
        };
        // Last, so a refused or failed write leaves the old file where it was. It is in git, which is the way back.
        std::fs::remove_file(self.flags.root.join(&plan.source)).map_err(|e| {
            format!(
                "{} could not be deleted (delete it by hand: Renovate would read it instead of {RENDERED}): {e}",
                plan.source
            )
        })?;
        io.say(&format!(
            "deleted {}: its rules are in {}",
            plan.source, plan.preset.path
        ));
        Ok(())
    }

    fn run_apply(&mut self, io: &mut Io) -> Result<i32, String> {
        use scaffold_core::apply::apply;
        let hashes = self
            .presets
            .iter()
            .map(|p| (p.path.clone(), scaffold_core::manifest::sha256(&p.text)))
            .collect::<std::collections::BTreeMap<_, _>>();
        let plan = apply(
            &self.contract,
            &self.flags.root,
            &self.apply_options(true, hashes.clone()),
        )
        .map_err(|e| e.to_string())?;
        if !plan.refusals.is_empty() {
            io.complain(&format!(
                "refused {} file(s), nothing was written:\n  {}",
                plan.refusals.len(),
                plan.refusals.join("\n  ")
            ));
            return Ok(EXIT_REFUSED);
        }
        if !self.flags.write {
            io.say(&format!(
                "migrate: {}. Nothing was written. Run again with --write to write scaffold.pkl{} and the new files.",
                self.counts,
                self.kept_suffix()
            ));
            return Ok(EXIT_OK);
        }
        let mut written_files: Vec<PathBuf> = Vec::new();
        let undo = |files: &[PathBuf]| files.iter().for_each(|f| drop(std::fs::remove_file(f)));
        for preset in &self.presets {
            let path = self.flags.root.join(".scaffold").join(&preset.path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("could not make {}: {e}", parent.display()))?;
            }
            if let Err(e) = write_new(&path, &preset.text) {
                undo(&written_files);
                return Err(e);
            }
            written_files.push(path);
        }
        let config_path = self.flags.root.join(NEW_CONFIG);
        if let Err(e) = write_new(&config_path, &self.text) {
            undo(&written_files);
            return Err(e);
        }
        written_files.push(config_path);
        let written = match apply(
            &self.contract,
            &self.flags.root,
            &self.apply_options(false, hashes),
        ) {
            Ok(done) if done.refusals.is_empty() => done.written,
            Ok(done) => {
                undo(&written_files);
                io.complain(&format!(
                    "refused {} file(s):\n  {}",
                    done.refusals.len(),
                    done.refusals.join("\n  ")
                ));
                return Ok(EXIT_REFUSED);
            }
            Err(e) => {
                undo(&written_files);
                return Err(e.to_string());
            }
        };
        self.delete_moved(io)?;
        self.delete_orphans(io)?;
        let kept = self.kept_suffix();
        io.say(&format!(
            "migrate: {}. Wrote .scaffold/config.pkl{kept} and {written} file(s). Next: run mise lock, then commit.",
            self.counts
        ));
        if !self.accepted.is_empty() {
            io.say("replaced by --accept-builtins (the git diff of the adoption commit is the full record):");
            for path in &self.accepted {
                io.say(&format!("  {path}"));
            }
        }
        Ok(EXIT_OK)
    }
}

/// `migrate`: brings an existing repository under the scaffold. It renders the Builtins for the options in memory and lists, for
/// each file, whether it is identical to the Builtin, drifted from it, or new, and which files are the repository's own. Nothing is
/// written without `--write`. `--write` is refused while any file has drifted, unless `--as-presets` keeps each drifted file as a
/// Preset: then the config with the Presets is evaluated first, and every file must come out identical or nothing is written.
/// Otherwise it writes `scaffold.pkl` and the new files, and overwrites only the YAML files that are equal to the render and
/// differ in their text.
pub(super) fn run_migrate(flags: &Flags, env: &Env, io: &mut Io) -> Result<i32, String> {
    if flags.json && flags.write {
        io.complain("--json cannot be used with --write: the document is the report of a dry run");
        return Ok(EXIT_USAGE);
    }
    if flags.json {
        io.notes = Some(Vec::new());
    }
    let mut document = None;
    let code = migrate(flags, env, io, &mut document)?;
    // No document when the run stopped before the files were classified: stderr says why.
    if let (Some(notes), Some(document)) = (io.notes.take(), document) {
        let _ = writeln!(io.out, "{}", document.render(&notes, code));
    }
    Ok(code)
}

fn migrate(
    flags: &Flags,
    env: &Env,
    io: &mut Io,
    document: &mut Option<migrate_json::Document>,
) -> Result<i32, String> {
    use scaffold_core::migrate::classify;
    use scaffold_core::renovate_move;
    let shadowing = renovate_move::shadowing(&flags.root);
    let flags = Flags {
        renovate_as_rendered: shadowing.is_some(),
        ..flags.clone()
    };
    let Prepared {
        text,
        contract,
        package_version,
        request,
        package,
    } = match prepare("migrate", &flags, env, io)? {
        Ok(prepared) => prepared,
        Err(code) => return Ok(code),
    };
    let mut report = classify(&contract, &flags.root).map_err(|e| e.to_string())?;
    // The old Renovate file is reported as a move below, not as a file of the repository's own.
    report
        .entries
        .retain(|e| Some(&e.path) != shadowing.as_ref());
    let counts = print_migration_report(&report, io);
    let found = document.insert(migrate_json::Document::of(&report));
    let shape = if request.binary {
        scaffold_core::release_history::ReleaseShape::CargoDist
    } else {
        scaffold_core::release_history::ReleaseShape::Published
    };
    for warning in scaffold_core::release_history::detect(&flags.root).release_warnings(shape) {
        io.note("warning", &warning.to_string());
    }
    for warning in scaffold_core::commit_history::warnings(&contract, &flags.root) {
        io.note("warning", &warning.to_string());
    }
    for warning in scaffold_core::hk_shared::warnings(&contract, &flags.root) {
        io.note("warning", &warning.to_string());
    }
    for warning in scaffold_core::duplicates::warnings(&contract, &flags.root) {
        io.note("duplicate", &warning.to_string());
    }
    for warning in scaffold_core::own_report::warnings(&contract, &flags.root) {
        io.note("report", &warning.to_string());
    }
    let own = say_own_files(&contract, &flags.root, &report, io);
    let offered = say_offered(&text, &flags, io);
    found.offers(own, offered);
    let mut migration = Migration {
        flags,
        shadowing,
        text,
        contract,
        package_version,
        request,
        package,
        report,
        resolved: scaffold_core::migrate::Resolved::default(),
        accepted: Vec::new(),
        presets: Vec::new(),
        moved: None,
        orphans: Vec::new(),
        counts,
    };
    let code = migration.finish(env, io);
    found.decided(
        &migration.presets,
        migration.moved.as_ref(),
        &migration.orphans,
    );
    code
}

/// The workflows, scripts and actions of the repository's own, which the written config asks a reason for (ADR-0102).
fn say_own_files(
    contract: &scaffold_core::contract::Contract,
    root: &Path,
    report: &scaffold_core::migrate::Report,
    io: &mut Io,
) -> Vec<String> {
    let mut files = scaffold_core::local_files::undeclared(contract, root);
    // A file the package moves is not the repository's own.
    files.retain(|path| !report.moved.iter().any(|(_, from)| from == path));
    if contract.local_files.is_some() && !files.is_empty() {
        io.say(&format!(
            "localFiles is on: `check` fails until each of these {} file(s) of your own has a reason in the options of the config, or is replaced by the Builtin that does its job (docs/adopting.md, \"Local files\"):",
            files.len()
        ));
        for path in &files {
            io.say(&format!("  {path}"));
        }
    }
    files
}

/// The Builtins the written config leaves off, with the option for each. A package that has no list gives none, and says why.
fn say_offered(text: &str, flags: &Flags, io: &mut Io) -> Option<scaffold_core::catalog::Catalog> {
    match in_scratch(text, &[], |config| read_catalog(config, flags)) {
        Ok(catalog) => {
            for line in scaffold_core::catalog::offers(&catalog, None) {
                io.say(&line);
            }
            Some(catalog)
        }
        Err(reason) => {
            io.complain(&format!(
                "warning: the Builtins that are off were not listed: {reason}"
            ));
            None
        }
    }
}

impl Migration {
    /// Resolves the choices and, with them, writes or says what a write would do.
    fn finish(&mut self, env: &Env, io: &mut Io) -> Result<i32, String> {
        if let Some(code) = self.resolve(io)? {
            return Ok(code);
        }
        self.move_renovate()?;
        self.apply_presets(io)?;
        let replaced = self.resolved.overwrite.clone();
        self.orphans = self.find_orphans(&replaced)?;
        print_orphans(&self.orphans, self.flags.remove_orphans, io);
        if let Some(code) = self.guard_orphans(io) {
            return Ok(code);
        }
        let code = self.run_apply(io)?;
        if code == EXIT_OK && self.flags.write && self.request.telemetry == Some(true) {
            show_first_report(
                &self.flags.root.join(NEW_CONFIG),
                &self.flags,
                env,
                &self.contract,
                io,
            );
        }
        if code == EXIT_OK && self.flags.write {
            say_settings_hint(&self.contract, io);
        }
        Ok(code)
    }
}

/// `--accept-builtins`: the drifted files are replaced by the render, so git must hold what they held, because a write that fails
/// part-way does not restore the files it already replaced. A file the write also moves is checked at the path it has now. Returns
/// the paths that will be replaced, to be named after a successful write, or the exit code when `--write` is refused. A dry run
/// reports the check and what it would replace, and writes nothing.
fn accept_drifted(
    flags: &Flags,
    report: &scaffold_core::migrate::Report,
    paths: &[&str],
    io: &mut Io,
) -> Result<Vec<String>, i32> {
    if paths.is_empty() {
        let nothing = "no file has drifted, so --accept-builtins replaces nothing";
        io.line("guard", nothing, nothing);
        return Ok(Vec::new());
    }
    let held: Vec<&str> = paths.iter().map(|path| report.held_at(path)).collect();
    let reasons = scaffold_core::guard::replace_guard(&flags.root, &held);
    if flags.write && !reasons.is_empty() {
        io.complain(&format!(
            "refused: --accept-builtins needs git to hold what it replaces, nothing was written:\n  {}",
            reasons.join("\n  ")
        ));
        return Err(EXIT_REFUSED);
    }
    if !flags.write {
        let guard = if reasons.is_empty() {
            format!(
                "git guard: ok, {} file(s) to replace are tracked and the tree is clean",
                paths.len()
            )
        } else {
            format!(
                "git guard: a write would be refused:\n  {}",
                reasons.join("\n  ")
            )
        };
        io.line("guard", &guard, &guard);
        let count = format!("would replace {} file(s)", paths.len());
        io.line("guard", &count, &count);
    }
    Ok(paths.iter().map(|p| (*p).to_owned()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{go, here, package};

    #[test]
    fn a_written_migrate_ends_by_naming_the_settings_check_and_a_dry_run_does_not() {
        for (extra, named) in [
            (&["--write"][..], true),
            (&["--write", "--telemetry"], true),
            (&[], false),
            (&["--json"], false),
        ] {
            let dir = tempfile::tempdir().expect("a folder");
            let (package, root) = (package(), dir.path().display().to_string());
            let mut items = vec![
                "migrate",
                "--root",
                &root,
                "--allow-local-package",
                &package,
            ];
            items.extend_from_slice(extra);
            let (code, out, err) = go(&items, &here());
            assert_eq!(code, EXIT_OK, "{err}");
            assert_eq!(
                out.lines()
                    .last()
                    .unwrap()
                    .starts_with("Security settings: "),
                named,
                "{extra:?}: {out}"
            );
            assert_eq!(out.contains("settings check"), named, "{extra:?}: {out}");
        }
    }

    #[test]
    fn migrate_shows_the_report_only_after_a_write_that_turned_telemetry_on() {
        let migrate = |extra: &[&str]| {
            let dir = tempfile::tempdir().expect("a folder");
            let (package, root) = (package(), dir.path().display().to_string());
            let mut items = vec![
                "migrate",
                "--root",
                root.as_str(),
                "--allow-local-package",
                package.as_str(),
            ];
            items.extend_from_slice(extra);
            let (code, out, err) = go(&items, &here());
            assert_eq!(code, EXIT_OK, "{err}");
            out.contains("telemetry is on.")
        };
        assert!(migrate(&["--write", "--telemetry"]));
        assert!(!migrate(&["--telemetry"]));
        assert!(!migrate(&["--write", "--no-telemetry"]));
        assert!(!migrate(&["--write"]));
    }
}
