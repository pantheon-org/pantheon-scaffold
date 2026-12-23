import { isIssueNumber } from "../binding/is-issue-number"
import type { PrState, Run } from "../types"
import { runGh } from "./run-gh"

/** The newest pull request opened from `branch`, with its state, or `undefined`. */
export const prForBranch = async (
  run: Run,
  cwd: string,
  branch: string,
  env: Readonly<Record<string, string | undefined>>,
): Promise<{ pr: number; state: PrState } | undefined> => {
  const args = ["pr", "list", "--head", branch, "--state", "all", "--json", "number,state", "--limit", "1"]
  const { code, stdout } = await runGh(run, args, cwd, env)
  if (code !== 0) return undefined
  try {
    const parsed: unknown = JSON.parse(stdout)
    if (!Array.isArray(parsed)) return undefined
    const first: unknown = parsed[0]
    if (typeof first !== "object" || first === null) return undefined
    const { number, state } = first as Record<string, unknown>
    if (!isIssueNumber(number) || (state !== "OPEN" && state !== "MERGED" && state !== "CLOSED")) return undefined
    return { pr: number, state }
  } catch {
    return undefined
  }
}
