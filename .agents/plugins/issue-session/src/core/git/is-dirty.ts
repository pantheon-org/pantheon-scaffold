import { GIT_TIMEOUT_MS } from "../constants"
import type { Run } from "../types"

/** Whether `git status` lists any change, or `undefined` when git fails. */
export const isDirty = async (run: Run, cwd: string): Promise<boolean | undefined> => {
  const { code, stdout } = await run(["git", "status", "--porcelain"], { cwd, timeoutMs: GIT_TIMEOUT_MS })
  return code === 0 ? stdout.trim() !== "" : undefined
}
