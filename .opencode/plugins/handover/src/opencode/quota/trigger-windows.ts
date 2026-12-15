import type { HandoverTrigger } from "../../core/types"
import type { HandoverOptions } from "../config"
import type { QuotaReading } from "./types"

/**
 * The windows in a reading, least room first. Only rows that report a percentage count: dates,
 * unlimited plans and balances say nothing about how close the allowance is to its limit.
 */
export const triggerWindows = (
  reading: QuotaReading | undefined,
  options: HandoverOptions,
): HandoverTrigger[] => {
  if (!reading) return []
  const allowed = options.windows.map((window) => window.toLowerCase())
  return reading.windows
    .filter((window) => !allowed.length || allowed.includes(window.window.toLowerCase()))
    .sort((left, right) => right.used_percent - left.used_percent)
}
