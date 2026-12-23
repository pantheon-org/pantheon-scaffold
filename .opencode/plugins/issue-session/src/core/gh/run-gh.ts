import { GH_TIMEOUT_MS } from "../constants"
import type { ProcessResult, Run } from "../types"

/**
 * Runs `gh` with `env`. When that fails and `GH_TOKEN` is set, it runs once more without it, so a
 * stale token in the environment does not hide the keyring login.
 */
export const runGh = async (
  run: Run,
  args: readonly string[],
  cwd: string,
  env: Readonly<Record<string, string | undefined>>,
): Promise<ProcessResult> => {
  const first = await run(["gh", ...args], { cwd, env, timeoutMs: GH_TIMEOUT_MS })
  if (first.code === 0 || env.GH_TOKEN === undefined) return first
  const { GH_TOKEN: _dropped, ...rest } = env
  return run(["gh", ...args], { cwd, env: rest, timeoutMs: GH_TIMEOUT_MS })
}
