import { GIT_TIMEOUT_MS } from "../constants"
import type { Run } from "../types"

/** The commit checked out in `cwd`, or `undefined` when git fails. */
export const headCommit = async (run: Run, cwd: string): Promise<string | undefined> => {
  const { code, stdout } = await run(["git", "rev-parse", "HEAD"], { cwd, timeoutMs: GIT_TIMEOUT_MS })
  const sha = stdout.trim()
  return code === 0 && sha !== "" ? sha : undefined
}
