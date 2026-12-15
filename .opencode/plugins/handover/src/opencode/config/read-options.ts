import { booleanOption } from "./boolean-option"
import { clampedNumber } from "./clamped-number"
import { DEFAULT_OPTIONS } from "./constants"
import { listOption } from "./list-option"
import { textOption } from "./text-option"
import type { HandoverOptions } from "./types"

export const readOptions = (raw: Record<string, unknown> | undefined): HandoverOptions => {
  const options = { ...DEFAULT_OPTIONS }
  if (!raw) return options

  options.enabled = booleanOption(raw.enabled, options.enabled)
  options.directory = textOption(raw.directory, options.directory)
  options.provider = textOption(raw.provider, options.provider)
  options.windows = listOption(raw.windows, options.windows)
  options.thresholdPercent = clampedNumber(raw.thresholdPercent, 1, 100, options.thresholdPercent)
  options.pollMs = clampedNumber(raw.pollMs, 5_000, 60 * 60_000, options.pollMs)
  options.refreshMinutes = clampedNumber(raw.refreshMinutes, 1, 24 * 60, options.refreshMinutes)
  options.maxSnapshotAgeMs = clampedNumber(raw.maxSnapshotAgeMs, 60_000, 24 * 60 * 60_000, options.maxSnapshotAgeMs)
  options.quotaRpcTimeoutMs = clampedNumber(raw.quotaRpcTimeoutMs, 100, 10_000, options.quotaRpcTimeoutMs)
  options.includeChildSessions = booleanOption(raw.includeChildSessions, options.includeChildSessions)
  options.busyMaxAgeMs = clampedNumber(raw.busyMaxAgeMs, 60_000, 7 * 24 * 60 * 60_000, options.busyMaxAgeMs)
  options.redact = booleanOption(raw.redact, options.redact)
  options.maxFieldChars = clampedNumber(raw.maxFieldChars, 500, 50_000, options.maxFieldChars)
  options.debug = booleanOption(raw.debug, options.debug)
  return options
}
