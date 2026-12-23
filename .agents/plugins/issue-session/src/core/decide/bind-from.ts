import { issueFromBranch } from "../issue/issue-from-branch"
import { issueFromTitle } from "../issue/issue-from-title"
import type { Binding } from "../types"

/**
 * A new binding from what the session shows now: the checked-out branch first, as the rule reads
 * the number from the branch, then a title that starts with `#N`. `undefined` when neither names one.
 */
export const bindFrom = (
  branch: string | undefined,
  title: string | undefined,
  types: readonly string[],
): Binding | undefined => {
  const fromBranch = branch === undefined ? undefined : issueFromBranch(branch, types)
  if (fromBranch !== undefined) return { issue: fromBranch, source: "branch", blockers: [], titleOptOut: false }
  const fromTitle = issueFromTitle(title)
  if (fromTitle !== undefined) return { issue: fromTitle, source: "title", blockers: [], titleOptOut: false }
  return undefined
}
