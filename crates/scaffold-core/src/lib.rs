//! Shared types of the pantheon-scaffold runner.
//!
//! The Rust runner must reproduce the TypeScript runner's behaviour (plan decision 7), so these types and their error
//! messages follow `runner/src/contract.ts` and `runner/src/manifest.ts`.

pub mod action_updates;
pub mod config_name;
pub mod contract;
#[cfg(test)]
mod contract_drift;
#[cfg(feature = "schema")]
pub mod contract_schema;
pub mod guard;
pub mod hk_shared;
pub mod layout;
pub mod lock;
pub mod manifest;
pub mod mode;
pub mod path_moves;
pub mod paths;
pub mod pkl;
pub mod schema;

pub mod agent_policy;
pub mod apply;
pub mod atomic;
pub mod attestation;
pub mod attribution;
pub mod backlog;
pub mod cache_folders;
pub mod catalog;
pub mod check;
pub mod checksums;
pub mod commit_history;
pub mod dependency_dashboard;
pub mod detach;
pub mod doctor;
pub mod drift_summary;
pub mod duplicates;
pub mod equality;
pub mod file_size;
pub mod freshness;
pub mod http;
pub mod init;
pub mod knownbad;
pub mod latest;
pub mod local_files;
pub mod lockcheck;
pub mod migrate;
pub mod migrate_error;
pub mod moved;
pub mod orphans;
pub mod own_report;
pub mod own_repository;
pub mod pinmask;
pub mod pins;
pub mod preflight;
pub mod presets;
pub mod release_automerge;
pub mod release_history;
pub mod relocate;
pub mod renamed_workflows;
pub mod render;
pub mod renovate_move;
pub mod required_checks;
pub mod security_text;
pub mod semver;
pub mod settings;
pub mod site;
pub mod skills;
pub mod telemetry;
pub mod template;
#[cfg(test)]
mod testutil;
pub mod tools;
pub mod upgrade;
pub mod upgrade_error;
pub mod upgrade_preview;
pub mod versions;
