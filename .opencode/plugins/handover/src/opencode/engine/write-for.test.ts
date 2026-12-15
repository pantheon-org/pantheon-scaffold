import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { DEFAULT_OPTIONS } from "../config"
import type { PluginContext, SessionInfoLike } from "../types"
import { createEngine } from "./create-engine"
import { writeFor } from "./write-for"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-write-for-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

const now = Date.parse("2026-12-14T02:53:00.000Z")

const session: SessionInfoLike = {
  id: "ses_abc",
  title: "Fix the doctor verdict",
  time: { created: now - 60_000, updated: now, busy: now },
  location: { directory },
}

const ctx = {
  location: { directory },
  options: {},
  session: {
    get: async () => session,
    context: async () => [{ type: "user", text: "Do the work" }],
    list: async () => ({ data: [session] }),
  },
  storage: { get: async () => undefined, set: async () => Promise.reject(new Error("read-only")), remove: async () => {} },
  vcs: { get: async () => ({ data: { branch: { current: "main" } } }) },
} as unknown as PluginContext

describe("writeFor", () => {
  test("records a manual note and survives a storage failure", async () => {
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    const note = await writeFor(engine, session, undefined, "manual", now)
    expect(note.meta.reason).toBe("manual")
    expect(note.timeline[0]).toContain("written on request")
  })

  test("uses the current time when none is given", async () => {
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    const note = await writeFor(engine, session, undefined, "command")
    expect(note.meta.created).toBeString()
  })
})
