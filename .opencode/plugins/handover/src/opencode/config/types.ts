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
