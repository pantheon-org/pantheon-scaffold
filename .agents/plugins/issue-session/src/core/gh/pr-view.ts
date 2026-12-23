import type { PrState, Run } from "../types"
import { runGh } from "./run-gh"

/** The state of pull request `pr` and its head commit, or `undefined` when gh cannot say. */
export const prView = async (
  run: Run,
  cwd: string,
  pr: number,
  env: Readonly<Record<string, string | undefined>>,
): Promise<{ state: PrState; headOid: string } | undefined> => {
  const { code, stdout } = await runGh(run, ["pr", "view", String(pr), "--json", "state,headRefOid"], cwd, env)
  if (code !== 0) return undefined
  try {
    const parsed: unknown = JSON.parse(stdout)
    if (typeof parsed !== "object" || parsed === null) return undefined
    const { state, headRefOid } = parsed as Record<string, unknown>
    if (state !== "OPEN" && state !== "MERGED" && state !== "CLOSED") return undefined
    if (typeof headRefOid !== "string" || headRefOid === "") return undefined
    return { state, headOid: headRefOid }
  } catch {
    return undefined
  }
}
