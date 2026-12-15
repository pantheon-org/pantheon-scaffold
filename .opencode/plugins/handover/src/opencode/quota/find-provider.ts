import { isRecord } from "./is-record"
import type { ProviderRows, SnapshotRow } from "./types"

export const findProvider = (
  snapshot: Record<string, unknown>,
  providerID: string,
): ProviderRows | undefined => {
  const providers = Array.isArray(snapshot.providers) ? snapshot.providers : undefined
  if (providers) {
    for (const candidate of providers) {
      if (!isRecord(candidate) || candidate.providerId !== providerID) continue
      const rows = Array.isArray(candidate.rows) ? (candidate.rows as SnapshotRow[]) : []
      return { rows, okAtMs: candidate.okAtMs, checkedAtMs: candidate.checkedAtMs }
    }
  }

  const entries = isRecord(snapshot.entries) ? Object.values(snapshot.entries) : []
  for (const candidate of entries) {
    if (!isRecord(candidate) || candidate.providerId !== providerID) continue
    const rows = Array.isArray(candidate.rows) ? (candidate.rows as SnapshotRow[]) : []
    return { rows, okAtMs: candidate.okAtMs, checkedAtMs: candidate.checkedAtMs }
  }
  return undefined
}
