/**
 * The decision the adapter makes: is a window nearly spent, and which running sessions are owed a
 * note? Kept apart from the plugin entry so a test can drive it with a fake server, and so another
 * harness can reuse the rule with its own quota reader.
 */

import { fileStamp, type HandoverMeta, type HandoverTrigger } from "../core/document.js"
import { findOpenForSession, writeNote, type HandoverNote } from "../core/store.js"
import { collectHandover, isBusy } from "./collect.js"
import type { HandoverOptions } from "./config.js"
import { readQuota, triggerWindows } from "./quota.js"
import type { PluginContext, SessionInfoLike } from "./types.js"

/** When each session's note was last written, so a long turn is refreshed rather than rewritten. */
export type WrittenAt = Map<string, number>

export interface EngineResult {
  /** `written`, `below-threshold`, `stale-quota`, `no-quota`, `quiet`. */
  outcome: "written" | "below-threshold" | "stale-quota" | "no-quota" | "quiet"
  paths: string[]
  trigger?: HandoverTrigger
}

export class Engine {
  private readonly writtenAt: WrittenAt = new Map()

  constructor(
    private readonly ctx: PluginContext,
    private readonly options: HandoverOptions,
    private readonly directory: string,
    private readonly root: string,
  ) {}

  /** Sessions that are running now, excluding subagents unless the options say otherwise. */
  async busySessions(now = Date.now()): Promise<SessionInfoLike[]> {
    const page = await this.ctx.session.list({ directory: this.root, limit: 100 })
    return (page.data ?? []).filter(
      (session) =>
        isBusy(session, now, this.options.busyMaxAgeMs) &&
        (this.options.includeChildSessions || !session.parentID),
    )
  }

  async writeFor(
    session: SessionInfoLike,
    trigger: HandoverTrigger | undefined,
    reason: HandoverMeta["reason"],
  ): Promise<HandoverNote> {
    const collected = await collectHandover(this.ctx, session, this.options)
    const previous = await findOpenForSession(this.directory, session.id)
    const nowIso = new Date().toISOString()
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
    const note = await writeNote({ directory: this.directory, meta, facts: collected.facts, timeline, previous })
    await this.ctx.storage
      .set(`session/${session.id}`, { id: meta.id, path: note.path })
      .catch(() => {})
    return note
  }

  /** One pass: read the quota, and hand over every running session that is due one. */
  async tick(now = Date.now()): Promise<EngineResult> {
    const reading = await readQuota(this.ctx, this.options, now)
    if (!reading) return { outcome: "no-quota", paths: [] }
    if (reading.stale) return { outcome: "stale-quota", paths: [] }

    const trigger = triggerWindows(reading, this.options)[0]
    if (!trigger || trigger.used_percent < this.options.thresholdPercent) {
      return { outcome: "below-threshold", paths: [] }
    }

    const paths: string[] = []
    for (const session of await this.busySessions(now)) {
      const lastWrite = this.writtenAt.get(session.id) ?? 0
      if (now - lastWrite < this.options.refreshMinutes * 60_000) continue
      const note = await this.writeFor(session, trigger, "quota")
      this.writtenAt.set(session.id, now)
      paths.push(note.path)
    }
    return { outcome: paths.length ? "written" : "quiet", paths, trigger }
  }
}

function newHandoverId(iso: string): string {
  return `ho-${fileStamp(iso)}-${Math.random().toString(16).slice(2, 8)}`
}

function describeEvent(
  iso: string,
  reason: HandoverMeta["reason"],
  trigger: HandoverTrigger | undefined,
  refreshed: boolean,
  messages: number,
): string {
  const action = refreshed ? "refreshed" : "created"
  const why =
    reason === "quota" && trigger
      ? `${trigger.used_percent}% of the ${trigger.provider} ${trigger.window} window used`
      : reason === "command"
        ? "written on request (/handover)"
        : "written on request"
  return `${iso} ${action}: ${why}; ${messages} messages in the session`
}
