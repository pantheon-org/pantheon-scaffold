import type { HandoverOptions } from "../config"
import { finiteNumber } from "./finite-number"
import { findProvider } from "./find-provider"
import { isRecord } from "./is-record"
import { round } from "./round"
import type { QuotaReading } from "./types"

export const normaliseSnapshot = (
  payload: unknown,
  options: HandoverOptions,
  now: number,
  source: QuotaReading["source"],
): QuotaReading | undefined => {
  if (!isRecord(payload)) return undefined
  const snapshot = isRecord(payload.snapshot) ? payload.snapshot : payload
  const provider = findProvider(snapshot, options.provider)
  if (!provider) return undefined

  const checkedAt = finiteNumber(provider.okAtMs) ?? finiteNumber(provider.checkedAtMs) ?? 0
  const windows: QuotaReading["windows"] = []
  for (const raw of provider.rows) {
    const row = raw.row ?? raw
    if (row.type && row.type !== "quota") continue
    const remaining = finiteNumber(row.percentRemaining)
    if (remaining === undefined) continue
    if (!row.window && !row.label) continue
    windows.push({
      provider: options.provider,
      window: row.window ?? row.label ?? "quota",
      used_percent: round(100 - remaining),
      remaining_percent: round(remaining),
      resets_at: typeof row.resetsAt === "string" ? row.resetsAt : undefined,
    })
  }
  if (!windows.length) return undefined
  return {
    windows,
    checkedAt,
    source,
    stale: !checkedAt || now - checkedAt > options.maxSnapshotAgeMs,
  }
}
