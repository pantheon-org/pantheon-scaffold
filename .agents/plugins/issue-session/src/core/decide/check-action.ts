import { issueFromBranch } from "../issue/issue-from-branch"
import type { Action, Binding, Verdict } from "../types"
import { refusal } from "./refusal"

/** What `checkAction` needs to know about the session. */
export interface CheckFacts {
  readonly binding: Binding | undefined
  readonly types: readonly string[]
  readonly currentBranch: string | undefined
  readonly bindingFile: string
}

/**
 * Whether one action may run: a branch, or a pull request from a branch (`--head`, else the current
 * branch), whose issue is neither the bound one nor an agreed blocker is refused. A branch with no
 * issue number, a merge and anything in an unbound session go ahead.
 */
export const checkAction = (action: Action, facts: CheckFacts): Verdict => {
  const { binding } = facts
  if (!binding || action.kind === "pr-merge") return { allow: true }
  const branch = action.kind === "branch" ? action.branch : (action.head ?? facts.currentBranch)
  const issue = branch === undefined ? undefined : issueFromBranch(branch, facts.types)
  if (issue === undefined || issue === binding.issue || binding.blockers.includes(issue)) return { allow: true }
  return { allow: false, reason: refusal(binding.issue, issue, facts.bindingFile) }
}
