//! This repository is the package's own, so the `.scaffold` layout leaves it alone (ADR-0064), and a fixture, which amends the
//! package from outside the repository it renders into, is a consumer.

use scaffold_core::own_repository::is_package_repository;
use scaffold_package_tests::pkg::{fixture, root};

#[test]
fn this_repository_is_the_package_repository() {
    assert!(is_package_repository(
        &root(),
        &root().join(".scaffold.pkl")
    ));
}

#[test]
fn a_fixture_rendered_into_another_root_is_a_consumer() {
    let out = tempfile::tempdir().unwrap();
    assert!(!is_package_repository(out.path(), &fixture("minimal")));
}
