import { GIT_TIMEOUT_MS } from "../constants"
import type { Run } from "../types"

/**
 * How many commits reachable from `HEAD` are on no remote-tracking branch, or `undefined` when git
 * fails. After a squash merge with the remote branch deleted this counts the branch's own commits,
 * so the caller also compares `HEAD` with the merged PR's head commit.
 */
export const notOnRemotes = async (run: Run, cwd: string): Promise<number | undefined> => {
  const args = ["git", "rev-list", "--count", "HEAD", "--not", "--remotes"]
  const { code, stdout } = await run(args, { cwd, timeoutMs: GIT_TIMEOUT_MS })
  const count = Number(stdout.trim())
  return code === 0 && stdout.trim() !== "" && Number.isInteger(count) ? count : undefined
}
