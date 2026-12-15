import { homedir } from "node:os"
import { join } from "node:path"

/** `${XDG_STATE_HOME:-~/.local/state}/opencode/opencode-quota/snapshot-v6.json`. */
export const quotaSnapshotPath = (): string => {
  const state = process.env.XDG_STATE_HOME?.trim() || join(homedir(), ".local", "state")
  return join(state, "opencode", "opencode-quota", "snapshot-v6.json")
}
