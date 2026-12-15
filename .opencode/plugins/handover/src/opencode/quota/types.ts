import type { HandoverTrigger } from "../../core/types"

export interface QuotaReading {
  windows: HandoverTrigger[]
  checkedAt: number
  source: "rpc" | "file"
  stale: boolean
}

export interface SnapshotRow {
  row?: SnapshotRow
  providerId?: string
  label?: string
  type?: string
  window?: string
  percentRemaining?: number
  resetsAt?: string
}

export interface ProviderRows {
  rows: SnapshotRow[]
  okAtMs?: unknown
  checkedAtMs?: unknown
}
