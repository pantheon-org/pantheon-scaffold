import { readQuota, triggerWindows } from "../quota"
import { busySessions } from "./busy-sessions"
import type { Engine, EngineResult } from "./types"
import { writeFor } from "./write-for"

/** One pass: read the quota, and hand over every running session that is due one. */
export const tick = async (engine: Engine, now = Date.now()): Promise<EngineResult> => {
  const reading = await readQuota(engine.ctx, engine.options, now)
  if (!reading) return { outcome: "no-quota", paths: [] }
  if (reading.stale) return { outcome: "stale-quota", paths: [] }

  const trigger = triggerWindows(reading, engine.options)[0]
  if (!trigger || trigger.used_percent < engine.options.thresholdPercent) {
    return { outcome: "below-threshold", paths: [] }
  }

  const paths: string[] = []
  for (const session of await busySessions(engine, now)) {
    const lastWrite = engine.writtenAt.get(session.id) ?? 0
    if (now - lastWrite < engine.options.refreshMinutes * 60_000) continue
    const note = await writeFor(engine, session, trigger, "quota", now)
    engine.writtenAt.set(session.id, now)
    paths.push(note.path)
  }
  return { outcome: paths.length ? "written" : "quiet", paths, trigger }
}
