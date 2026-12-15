import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { findOpenForSession } from "../../core/store"
import { DEFAULT_OPTIONS } from "../config"
import type { MessageLike, PluginContext, SessionInfoLike } from "../types"
import { createEngine } from "./create-engine"
import { tick } from "./tick"

const now = Date.parse("2026-12-14T02:53:00.000Z")

let directory: string
let stateHome: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-engine-"))
  stateHome = await mkdtemp(join(tmpdir(), "handover-state-"))
  process.env.XDG_STATE_HOME = stateHome
})

afterEach(async () => {
  delete process.env.XDG_STATE_HOME
  await rm(directory, { recursive: true, force: true })
  await rm(stateHome, { recursive: true, force: true })
})

const messages: MessageLike[] = [
  { type: "user", text: "Fix the doctor verdict." },
  {
    type: "assistant",
    content: [
      { type: "text", text: "Halfway there." },
      { type: "tool", name: "edit", state: { input: { filePath: "crates/scaffold-core/src/doctor.rs" } } },
    ],
  },
]

const busySession = (overrides: Partial<SessionInfoLike> = {}): SessionInfoLike => {
  return {
    id: "ses_abc",
    title: "Fix the doctor verdict",
    time: { created: now - 60_000, updated: now, busy: now },
    location: { directory: directory },
    ...overrides,
  }
}

const fakeContext = (input: {
  sessions: SessionInfoLike[]
  percentRemaining?: number
  okAtMs?: number
  rpcFails?: boolean
}): PluginContext => {
  const present = input.percentRemaining ?? 8
  const checked = input.okAtMs ?? now
  return {
    location: { directory },
    options: {},
    rpc: () => ({
      snapshot: async () => {
        if (input.rpcFails) throw new Error("quota plugin is not loaded")
        return {
          snapshot: {
            version: 6,
            providers: [
              {
                providerId: "opencode-go",
                label: "Go",
                okAtMs: checked,
                refreshing: false,
                rows: [{ type: "quota", window: "five_hour", percentRemaining: present, resetsAt: "2026-12-14T07:25:06.000Z" }],
              },
            ],
          },
        }
      },
    }),
    session: {
      list: async () => ({ data: input.sessions }),
      get: async ({ sessionID }) => input.sessions.find((session) => session.id === sessionID)!,
      context: async () => messages,
      synthetic: async () => {},
    },
    storage: { get: async () => undefined, set: async () => {}, remove: async () => {} },
    vcs: { get: async () => ({ data: { branch: { current: "fix/303-doctor-verdict" } } }) },
  } as unknown as PluginContext
}

describe("tick", () => {
  test("writes a note for a running session once a window passes the threshold", async () => {
    const engine = createEngine(fakeContext({ sessions: [busySession()] }), DEFAULT_OPTIONS, directory, directory)
    const result = await tick(engine, now)

    expect(result.outcome).toBe("written")
    expect(result.trigger?.used_percent).toBe(92)
    expect(result.paths).toHaveLength(1)

    const note = await findOpenForSession(directory, "ses_abc")
    expect(note?.meta.reason).toBe("quota")
    expect(note?.meta.trigger?.window).toBe("five_hour")
    expect(note?.body).toContain("Fix the doctor verdict.")
    expect(note?.body).toContain("crates/scaffold-core/src/doctor.rs")
    expect(note?.timeline[0]).toContain("92% of the opencode-go five_hour window used")
  })

  test("does not spend a second note on the same session before the refresh interval", async () => {
    const ctx = fakeContext({ sessions: [busySession()] })
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    await tick(engine, now)
    const again = await tick(engine, now + 1_000)
    expect(again.outcome).toBe("quiet")
    expect(again.paths).toEqual([])
  })

  test("refreshes the same note after the refresh interval", async () => {
    const ctx = fakeContext({ sessions: [busySession()] })
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    await tick(engine, now)
    const later = now + (DEFAULT_OPTIONS.refreshMinutes + 1) * 60_000
    const refreshed = await tick(engine, later)

    expect(refreshed.outcome).toBe("written")
    const note = await findOpenForSession(directory, "ses_abc")
    expect(note?.timeline).toHaveLength(2)
  })

  test("stays quiet below the threshold", async () => {
    const ctx = fakeContext({ sessions: [busySession()], percentRemaining: 50 })
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    expect((await tick(engine, now)).outcome).toBe("below-threshold")
    expect(await findOpenForSession(directory, "ses_abc")).toBeUndefined()
  })

  test("ignores a snapshot old enough to be a guess", async () => {
    const ctx = fakeContext({ sessions: [busySession()], okAtMs: now - 60 * 60_000 })
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    expect((await tick(engine, now)).outcome).toBe("stale-quota")
  })

  test("reports when no quota source answers", async () => {
    const ctx = fakeContext({ sessions: [busySession()], rpcFails: true })
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    expect((await tick(engine, now)).outcome).toBe("no-quota")
  })

  test("leaves a subagent session to the parent", async () => {
    const child = busySession({ id: "ses_child", parentID: "ses_abc" })
    const engine = createEngine(fakeContext({ sessions: [child] }), DEFAULT_OPTIONS, directory, directory)
    expect((await tick(engine, now)).outcome).toBe("quiet")
  })

  test("hands a subagent session over when the options ask for it", async () => {
    const child = busySession({ id: "ses_child", parentID: "ses_abc" })
    const options = { ...DEFAULT_OPTIONS, includeChildSessions: true }
    const engine = createEngine(fakeContext({ sessions: [child] }), options, directory, directory)
    expect((await tick(engine, now)).outcome).toBe("written")
  })

  test("leaves idle and archived sessions alone", async () => {
    const idle = busySession({ id: "ses_idle", time: { created: 0, updated: now, busy: now - 5000, idle: now - 1000 } })
    const archived = busySession({ id: "ses_archived", time: { created: 0, updated: now, busy: now, archived: now } })
    const engine = createEngine(fakeContext({ sessions: [idle, archived] }), DEFAULT_OPTIONS, directory, directory)
    expect((await tick(engine, now)).outcome).toBe("quiet")
  })
})
