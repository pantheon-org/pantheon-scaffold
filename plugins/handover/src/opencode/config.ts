/**
 * The plugin's options: what counts as "close to the limit", where notes go, and how much of the
 * transcript is quoted. Everything has a default that suits the OpenCode Go allowance, so the
 * plugin works with no configuration at all.
 */

export interface HandoverOptions {
  enabled: boolean
  /** Relative to the project root, or absolute. */
  directory: string
  /** The quota provider to read. */
  provider: string
  /** Which of the provider's windows can trigger a note. Empty means all of them. */
  windows: string[]
  /** Used percent at which a note is taken. */
  thresholdPercent: number
  /** How often to look at the quota, in milliseconds. */
  pollMs: number
  /** Above the threshold, how long before a session's note is refreshed, in minutes. */
  refreshMinutes: number
  /** How old a snapshot may be before it is ignored, in milliseconds. */
  maxSnapshotAgeMs: number
  /** How long the quota RPC may take before the snapshot file is read instead. */
  quotaRpcTimeoutMs: number
  /** Hand over sessions that were started by a subagent too. */
  includeChildSessions: boolean
  /** A session busy for longer than this is treated as a leftover from a crash, in milliseconds. */
  busyMaxAgeMs: number
  /** Redact credentials quoted from the transcript. */
  redact: boolean
  /** Cap on each quoted text field, in characters. */
  maxFieldChars: number
  /** Log what the plugin does to stderr. */
  debug: boolean
}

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

export function readOptions(raw: Record<string, unknown> | undefined): HandoverOptions {
  const options = { ...DEFAULT_OPTIONS }
  if (!raw) return options

  options.enabled = boolean(raw.enabled, options.enabled)
  options.directory = text(raw.directory, options.directory)
  options.provider = text(raw.provider, options.provider)
  options.windows = list(raw.windows, options.windows)
  options.thresholdPercent = clamped(raw.thresholdPercent, 1, 100, options.thresholdPercent)
  options.pollMs = clamped(raw.pollMs, 5_000, 60 * 60_000, options.pollMs)
  options.refreshMinutes = clamped(raw.refreshMinutes, 1, 24 * 60, options.refreshMinutes)
  options.maxSnapshotAgeMs = clamped(raw.maxSnapshotAgeMs, 60_000, 24 * 60 * 60_000, options.maxSnapshotAgeMs)
  options.quotaRpcTimeoutMs = clamped(raw.quotaRpcTimeoutMs, 100, 10_000, options.quotaRpcTimeoutMs)
  options.includeChildSessions = boolean(raw.includeChildSessions, options.includeChildSessions)
  options.busyMaxAgeMs = clamped(raw.busyMaxAgeMs, 60_000, 7 * 24 * 60 * 60_000, options.busyMaxAgeMs)
  options.redact = boolean(raw.redact, options.redact)
  options.maxFieldChars = clamped(raw.maxFieldChars, 500, 50_000, options.maxFieldChars)
  options.debug = boolean(raw.debug, options.debug)
  return options
}

function boolean(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback
}

function text(value: unknown, fallback: string): string {
  return typeof value === "string" && value.trim() ? value.trim() : fallback
}

function list(value: unknown, fallback: string[]): string[] {
  if (Array.isArray(value)) {
    const items = value.filter((item): item is string => typeof item === "string" && Boolean(item.trim()))
    return items.map((item) => item.trim())
  }
  return fallback
}

function clamped(value: unknown, minimum: number, maximum: number, fallback: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return fallback
  return Math.min(maximum, Math.max(minimum, value))
}
