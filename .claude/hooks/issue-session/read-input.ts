import type { HookInput } from "./types"

/** The hook's stdin as a `HookInput`, or `undefined` when it is not JSON with the fields every event has. */
export const readInput = (text: string): HookInput | undefined => {
  try {
    const value: unknown = JSON.parse(text)
    if (typeof value !== "object" || value === null) return undefined
    const { session_id, cwd, hook_event_name } = value as Record<string, unknown>
    if (typeof session_id !== "string" || typeof cwd !== "string" || typeof hook_event_name !== "string") return undefined
    return value as HookInput
  } catch {
    return undefined
  }
}
