import type { HandoverOptions } from "../config"
import type { PluginContext } from "../types"
import { readRpc } from "./read-rpc"
import { readSnapshotFile } from "./read-snapshot-file"
import type { QuotaReading } from "./types"

export const readQuota = async (
  ctx: PluginContext,
  options: HandoverOptions,
  now: number,
): Promise<QuotaReading | undefined> => {
  const fromRpc = await readRpc(ctx, options, now)
  if (fromRpc) return fromRpc
  return readSnapshotFile(options, now)
}
