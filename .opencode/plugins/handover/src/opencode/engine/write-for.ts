import type { HandoverMeta, HandoverNote, HandoverTrigger } from "../../core/types"
import { findOpenForSession, writeNote } from "../../core/store"
import { collectHandover } from "../collect"
import type { SessionInfoLike } from "../types"
import { describeEvent } from "./describe-event"
import { newHandoverId } from "./new-handover-id"
import type { Engine } from "./types"

export const writeFor = async (
  engine: Engine,
  session: SessionInfoLike,
  trigger: HandoverTrigger | undefined,
  reason: HandoverMeta["reason"],
  now: number = Date.now(),
): Promise<HandoverNote> => {
  const collected = await collectHandover(engine.ctx, session, engine.options, now)
  const previous = await findOpenForSession(engine.directory, session.id)
  const nowIso = new Date(now).toISOString()
  const meta: HandoverMeta = {
    handover: 1,
    id: previous?.meta.id ? String(previous.meta.id) : newHandoverId(nowIso),
    status: "open",
    created: previous?.meta.created ? String(previous.meta.created) : nowIso,
    updated: nowIso,
    reason,
    trigger,
    session: collected.session,
  }
  const timeline = [...(previous?.timeline ?? [])]
  timeline.push(describeEvent(nowIso, reason, trigger, Boolean(previous), collected.messages))
  const note = await writeNote({
    directory: engine.directory,
    meta,
    facts: collected.facts,
    timeline,
    previous,
  })
  await engine.ctx.storage.set(`session/${session.id}`, { id: meta.id, path: note.path }).catch(() => {})
  return note
}
