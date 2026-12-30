//! `migrate --json` (#969): the dry run as one document, built from the same values the text report prints.

use scaffold_core::catalog::Catalog;
use scaffold_core::migrate::{Class, PresetFile, Report};
use scaffold_core::orphans::Orphan;
use scaffold_core::renovate_move::Move;
use serde_json::{Value, json};

/// Raised when a field is renamed or removed, or changes its meaning. A new field does not raise it.
const SCHEMA_VERSION: u32 = 1;

pub(super) struct Document {
    files: Vec<Value>,
    moves: Vec<Value>,
    counts: Value,
    presets: Vec<Value>,
    renovate_move: Value,
    orphans: Vec<Value>,
    own_files: Vec<String>,
    builtins_off: Value,
}

impl Document {
    /// What the classification found, before any choice for a drifted file is applied.
    pub(super) fn of(report: &Report) -> Self {
        Self {
            files: report
                .entries
                .iter()
                .map(|e| {
                    json!({
                        "path": e.path,
                        "class": e.class.label(),
                        "explanation": e.explanation,
                        "equal_as_yaml_different_text": e.text_differs,
                    })
                })
                .collect(),
            moves: report
                .moved
                .iter()
                .map(|(to, from)| json!({"from": from, "to": to}))
                .collect(),
            counts: json!({
                "identical": report.count(Class::Identical),
                "drifted": report.count(Class::Drifted),
                "new": report.count(Class::New),
                "per_repo": report.count(Class::PerRepo),
            }),
            presets: Vec::new(),
            renovate_move: Value::Null,
            orphans: Vec::new(),
            own_files: Vec::new(),
            builtins_off: Value::Null,
        }
    }

    /// The repository's own files that need a reason, and the Builtins that are off: `null` when the package has no list of them.
    pub(super) fn offers(&mut self, own_files: Vec<String>, catalog: Option<Catalog>) {
        self.own_files = own_files;
        self.builtins_off = catalog.map_or(Value::Null, |catalog| {
            catalog
                .builtins
                .iter()
                .filter(|b| !b.on)
                .map(|b| {
                    json!({
                        "name": b.name,
                        "summary": b.summary,
                        "switch_on": b.switch_on,
                        "note": b.note,
                    })
                })
                .collect()
        });
    }

    /// What the choices add: the Presets, the Renovate move and the files left orphaned.
    pub(super) fn decided(
        &mut self,
        presets: &[PresetFile],
        moved: Option<&Move>,
        orphans: &[Orphan],
    ) {
        // The move's own Preset is named under `renovate_move`, as in the text.
        self.presets = presets
            .iter()
            .filter(|p| moved.is_none_or(|m| m.preset.path != p.path))
            .map(|p| json!({"path": p.path, "target": p.target, "adds": p.adds}))
            .collect();
        if let Some(m) = moved {
            self.renovate_move = json!({
                "source": m.source,
                "preset": m.preset.path,
                "carried": m.carried,
                "left_out": m.left_out,
            });
        }
        self.orphans = orphans
            .iter()
            .map(|o| json!({"path": o.path, "used_by": o.used_by}))
            .collect();
    }

    pub(super) fn render(&self, notes: &[(&str, String)], exit_code: i32) -> String {
        let notes: Vec<Value> = notes
            .iter()
            .map(|(kind, text)| json!({"kind": kind, "text": text}))
            .collect();
        let document = json!({
            "schema_version": SCHEMA_VERSION,
            "exit_code": exit_code,
            "counts": self.counts,
            "files": self.files,
            "moves": self.moves,
            "presets": self.presets,
            "renovate_move": self.renovate_move,
            "orphans": self.orphans,
            "own_files": self.own_files,
            "builtins_off": self.builtins_off,
            "notes": notes,
        });
        format!("{document:#}")
    }
}
