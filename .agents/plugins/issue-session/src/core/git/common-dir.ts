import { GIT_TIMEOUT_MS } from "../constants"
import type { Run } from "../types"

/** The absolute git common directory of `cwd`, shared by every worktree, or `undefined`. */
export const commonDir = async (run: Run, cwd: string): Promise<string | undefined> => {
  const args = ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"]
  const { code, stdout } = await run(args, { cwd, timeoutMs: GIT_TIMEOUT_MS })
  const dir = stdout.trim()
  return code === 0 && dir !== "" ? dir : undefined
}
