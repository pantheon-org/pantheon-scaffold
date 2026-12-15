import { isBusy } from "../collect"
import type { SessionInfoLike } from "../types"
import type { Engine } from "./types"

/** Sessions that are running now, excluding subagents unless the options say otherwise. */
export const busySessions = async (engine: Engine, now = Date.now()): Promise<SessionInfoLike[]> => {
  const page = await engine.ctx.session.list({ directory: engine.root, limit: 100 })
  return (page.data ?? []).filter(
    (session) =>
      isBusy(session, now, engine.options.busyMaxAgeMs) &&
      (engine.options.includeChildSessions || !session.parentID),
  )
}
