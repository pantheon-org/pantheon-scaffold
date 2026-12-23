import type { Binding } from "../types"
import { slugOf } from "./slug-of"
import { summaryOf } from "./summary-of"

/**
 * The title the session should have, `#N <summary>` then ` · PR #P` once the PR is known, or
 * `undefined` when it already has it or the user declined the rename.
 */
export const wantedTitle = (
  binding: Binding,
  current: string | undefined,
  branch: string | undefined,
): string | undefined => {
  if (binding.titleOptOut) return undefined
  const summary = summaryOf(current) || slugOf(branch) || "issue work"
  const pr = binding.pr === undefined ? "" : ` · PR #${binding.pr}`
  const wanted = `#${binding.issue} ${summary}${pr}`
  return wanted === current ? undefined : wanted
}
