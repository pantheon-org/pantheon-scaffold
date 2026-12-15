import { NUMERIC } from "./constants"
import { parseFlowSequence } from "./parse-flow-sequence"

export const parseScalar = (raw: string): unknown => {
  const value = raw.trim()
  if (!value || value === "~" || value === "null") return null
  if (value === "true") return true
  if (value === "false") return false
  if (value === "[]") return []
  if (value.startsWith("[")) return parseFlowSequence(value, parseScalar)
  if (value.startsWith('"')) {
    try {
      return JSON.parse(value)
    } catch {
      return value
    }
  }
  if (NUMERIC.test(value)) return Number(value)
  return value
}
