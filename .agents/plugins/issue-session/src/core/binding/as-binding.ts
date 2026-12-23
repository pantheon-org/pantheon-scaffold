import type { Binding, PrState } from "../types"
import { isIssueNumber } from "./is-issue-number"

const PR_STATES: readonly PrState[] = ["OPEN", "MERGED", "CLOSED"]

/** A binding read from disk, checked field by field; `undefined` when it is not one. */
export const asBinding = (value: unknown): Binding | undefined => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return undefined
  const record = value as Record<string, unknown>
  const { issue, source, pr, prState, blockers = [], titleOptOut = false, contextListed } = record
  if (!isIssueNumber(issue) || (source !== "branch" && source !== "title")) return undefined
  if (pr !== undefined && !isIssueNumber(pr)) return undefined
  if (prState !== undefined && !PR_STATES.includes(prState as PrState)) return undefined
  if (!Array.isArray(blockers) || !blockers.every(isIssueNumber)) return undefined
  if (typeof titleOptOut !== "boolean") return undefined
  const listed =
    contextListed === undefined ||
    (Array.isArray(contextListed) && contextListed.every((file) => typeof file === "string"))
  if (!listed) return undefined
  return {
    issue,
    source,
    ...(pr === undefined ? {} : { pr }),
    ...(prState === undefined ? {} : { prState: prState as PrState }),
    blockers,
    titleOptOut,
    ...(contextListed === undefined ? {} : { contextListed: contextListed as string[] }),
  }
}
