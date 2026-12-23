/** What the agent is told once the session's pull request has merged. */
export const mergedNote = (issue: number, pr: number): string =>
  `issue-session: PR #${pr} for #${issue} is merged. Check whether a follow-up issue is left to file from this work; ` +
  `if none is, archive this session (archive_session with "self"). The archive gate checks for uncommitted, unpushed and .context/ work.`
