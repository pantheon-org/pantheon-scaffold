import type { HandoverOptions } from "../config"
import { tick } from "../engine"
import type { Engine } from "../engine"
import { log } from "./log"

export interface TickState {
  running: boolean
  stopped: boolean
  warnedNoQuota: boolean
}

export const runTick = async (engine: Engine, options: HandoverOptions, state: TickState): Promise<void> => {
  if (state.running || state.stopped) return
  state.running = true
  try {
    const result = await tick(engine)
    if (result.outcome === "no-quota") {
      if (!state.warnedNoQuota) {
        state.warnedNoQuota = true
        console.error(
          "[handover] no quota source: add @slkiser/opencode-quota to opencode.jsonc before " +
            "this plugin. Automatic handovers are off; /handover and the tools still work.",
        )
      }
    } else {
      state.warnedNoQuota = false
    }
    if (result.outcome === "stale-quota") log(options, "the quota snapshot is stale; not handing over")
    for (const path of result.paths) log(options, `wrote ${path}`)
  } catch (error) {
    log(options, "tick failed", error)
  } finally {
    state.running = false
  }
}
