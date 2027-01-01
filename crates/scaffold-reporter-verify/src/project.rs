//! The projects the verifier serves (ADR-0104). A token's audience selects one, so a report can only reach the issue of the project it was
//! made for. The table is code, not Worker configuration, so the tests check the values that are deployed.

/// Who may report to a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reporters {
    /// Repositories of these owners, private or not. The receiver alone limits how often each one is kept.
    Owners(&'static [&'static str]),
    /// Any repository. One that is not public has to agree to be named, and each one posts at most one report a day.
    Anyone,
}

/// One project that receives reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Project {
    /// The audience a reporting job asks GitHub to put in its OIDC token.
    pub audience: &'static str,
    /// `owner/name` of the repository that holds the reports issue. The reporter App must be installed on it.
    pub repository: &'static str,
    /// The number of the open issue titled "Adoption reports" there. A wrong number makes every report fail with a 502.
    pub issue: u32,
    /// Who may report.
    pub reporters: Reporters,
}

/// Every project the verifier serves.
pub const PROJECTS: &[Project] = &[
    Project {
        audience: "pantheon-scaffold-adoption",
        repository: "pantheon-org/pantheon-scaffold",
        issue: 556,
        reporters: Reporters::Owners(&["pantheon-org", "thoroc"]),
    },
    Project {
        audience: "pantheon-skill-auditor-adoption",
        repository: "pantheon-org/pantheon-skill-auditor",
        issue: 147,
        reporters: Reporters::Anyone,
    },
];
