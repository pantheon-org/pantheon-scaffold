import { GIT_TIMEOUT_MS } from "../constants"
import type { Run } from "../types"

/** Whether the branch checked out in `cwd` has an upstream: one with none cannot have a pull request yet. */
export const hasUpstream = async (run: Run, cwd: string): Promise<boolean> => {
  const args = ["git", "rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]
  const { code } = await run(args, { cwd, timeoutMs: GIT_TIMEOUT_MS })
  return code === 0
}
