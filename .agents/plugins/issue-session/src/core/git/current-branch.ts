import { GIT_TIMEOUT_MS } from "../constants"
import type { Run } from "../types"

/** The branch checked out in `cwd`, or `undefined` when detached or git fails. */
export const currentBranch = async (run: Run, cwd: string): Promise<string | undefined> => {
  const { code, stdout } = await run(["git", "branch", "--show-current"], { cwd, timeoutMs: GIT_TIMEOUT_MS })
  const branch = stdout.trim()
  return code === 0 && branch !== "" ? branch : undefined
}
