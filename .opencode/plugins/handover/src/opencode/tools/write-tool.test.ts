import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { DEFAULT_OPTIONS } from "../config"
import { createEngine } from "../engine"
import type { PluginContext, SessionInfoLike } from "../types"
import { writeTool } from "./write-tool"

const now = Date.now()
let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-tool-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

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
  storage: { get: async () => undefined, set: async () => {}, remove: async () => {} },
  vcs: { get: async () => ({ data: { branch: { current: "main" } } }) },
} as unknown as PluginContext

describe("writeTool", () => {
  test("writes the note when a session is on the call", async () => {
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    const tool = writeTool(ctx, engine)
    const result = await tool.execute({ reason: "because" }, { sessionID: "ses_abc" })
    expect(result.content).toContain("Handover written (because):")
    expect(result.content).toContain(".md")
  })

  test("reports a missing session", async () => {
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    const result = await writeTool(ctx, engine).execute({}, {})
    expect(result.content).toBe("No session on this tool call.")
  })
})
