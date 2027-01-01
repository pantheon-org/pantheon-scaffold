//! The checks of the adoption reporter's verifier (ADR-0045, #553). A consumer that opted in proves which repository it is with the
//! GitHub Actions OIDC token of its run and sends a report; the verifier checks the token, checks the request against it, and posts the
//! report as a comment under the reporter App. This crate holds those checks as plain Rust with no I/O, so every rule is tested natively
//! and the Worker (`crates/scaffold-reporter-worker`) holds only the glue: fetching GitHub's keys, calling the GitHub API, reading secrets.
//!
//! - [`jwt`] verifies a GitHub Actions token against the published keys.
//! - [`app`] builds the short-lived token that authenticates as the App.
//! - [`project`] lists the projects it serves, one per token audience.
//! - [`request`] checks a request against the proven claims and builds the comment.

pub mod app;
pub mod jwt;
pub mod project;
pub mod request;
