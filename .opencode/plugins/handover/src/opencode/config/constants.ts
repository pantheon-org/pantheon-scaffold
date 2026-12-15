import type { HandoverOptions } from "./types"

export const DEFAULT_OPTIONS: HandoverOptions = {
  enabled: true,
  directory: ".context/handovers",
  provider: "opencode-go",
  windows: ["five_hour", "week", "month"],
  thresholdPercent: 90,
  pollMs: 60_000,
  refreshMinutes: 10,
  maxSnapshotAgeMs: 15 * 60_000,
  quotaRpcTimeoutMs: 1_500,
  includeChildSessions: false,
  busyMaxAgeMs: 6 * 60 * 60_000,
  redact: true,
  maxFieldChars: 6_000,
  debug: false,
}
