import type { HandoverOptions } from "../config"
import type { PluginContext } from "../types"
import { QUOTA_RPC } from "./constants"
import { normaliseSnapshot } from "./normalise-snapshot"
import type { QuotaReading } from "./types"
import { withTimeout } from "./with-timeout"

export const readRpc = async (
  ctx: PluginContext,
  options: HandoverOptions,
  now: number,
): Promise<QuotaReading | undefined> => {
  try {
    const client = ctx.rpc(QUOTA_RPC) as { snapshot(input: unknown): Promise<unknown> }
    const answer = await withTimeout(client.snapshot({}), options.quotaRpcTimeoutMs)
    return normaliseSnapshot(answer, options, now, "rpc")
  } catch {
    return undefined
  }
}
