//! The package built the way a release builds it, for a test that loads it from its package URI.

use std::path::Path;
use std::process::Command;

/// Builds the package of the pkl project in `source` into `out`. It skips pkl's publish check: the tests serve the package from a
/// folder, so a release of the version `source` names must not fail them (#659). The package build in `ci.yml` and the release build
/// keep the check.
///
/// # Panics
///
/// Panics when pkl does not start or cannot build the package.
pub fn build_package(source: &Path, out: &Path) {
    let built = Command::new("pkl")
        .args(["project", "package", "--skip-publish-check"])
        .arg(source)
        .arg("--output-path")
        .arg(out)
        .output()
        .expect("pkl runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
}
