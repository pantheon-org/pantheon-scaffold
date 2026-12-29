//! Consumers report at the same moment (one Monday cron), and each report starts one run of this repository's receiver. GitHub keeps one
//! pending run per concurrency group and cancels it when another arrives, unless the group says `queue: max`. A cancelled run is a report
//! that never reaches the page, and nothing else fails (#1119).

use scaffold_core::paths::WORKFLOWS_PREFIX;
use scaffold_package_tests::pkg::read;

#[test]
fn reports_that_arrive_together_all_wait_their_turn() {
    let text = read(&format!("{WORKFLOWS_PREFIX}repo-adoption-receiver.yml"));
    let concurrency: Vec<&str> = text
        .lines()
        .skip_while(|line| *line != "concurrency:")
        .skip(1)
        .take_while(|line| line.starts_with(' '))
        .map(str::trim)
        .collect();
    assert_eq!(
        concurrency,
        [
            "group: adoption-data",
            "cancel-in-progress: false",
            "queue: max"
        ]
    );
}
