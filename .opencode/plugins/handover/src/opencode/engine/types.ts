import type { HandoverTrigger } from "../../core/types"
import type { HandoverOptions } from "../config"
import type { PluginContext } from "../types"

/** When each session's note was last written, so a long turn is refreshed rather than rewritten. */
export type WrittenAt = Map<string, number>

export interface EngineResult {
  /** `written`, `below-threshold`, `stale-quota`, `no-quota`, `quiet`. */
  outcome: "written" | "below-threshold" | "stale-quota" | "no-quota" | "quiet"
  paths: string[]
  trigger?: HandoverTrigger
}

export interface Engine {
  ctx: PluginContext
  options: HandoverOptions
  directory: string
  root: string
  writtenAt: WrittenAt
}
