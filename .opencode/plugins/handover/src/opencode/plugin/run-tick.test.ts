import { afterEach, beforeEach, describe, expect, spyOn, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { DEFAULT_OPTIONS } from "../config"
import { createEngine } from "../engine"
import type { PluginContext } from "../types"
import { runTick } from "./run-tick"

let directory: string
let stateHome: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-tick-"))
  stateHome = await mkdtemp(join(tmpdir(), "handover-state-"))
  process.env.XDG_STATE_HOME = stateHome
})

afterEach(async () => {
  delete process.env.XDG_STATE_HOME
  await rm(directory, { recursive: true, force: true })
  await rm(stateHome, { recursive: true, force: true })
})

const fakeContext = (snapshot: () => Promise<unknown>): PluginContext => {
  return {
    location: { directory },
    options: {},
    rpc: () => ({ snapshot }),
    session: { list: async () => ({ data: [] }) },
  } as unknown as PluginContext
}

describe("runTick", () => {
  test("warns once about a missing quota source and resets after it returns", async () => {
    const error = spyOn(console, "error").mockImplementation(() => {})
    try {
      let fail = true
      const ctx = fakeContext(async () => {
        if (fail) throw new Error("missing")
        return { snapshot: { providers: [{ providerId: "opencode-go", okAtMs: Date.now(), rows: [{ type: "quota", window: "five_hour", percentRemaining: 50 }] }] } }
      })
      const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
      const state = { running: false, stopped: false, warnedNoQuota: false }
      await runTick(engine, DEFAULT_OPTIONS, state)
      await runTick(engine, DEFAULT_OPTIONS, state)
      expect(error).toHaveBeenCalledTimes(1)
      expect(state.warnedNoQuota).toBe(true)
      fail = false
      await runTick(engine, DEFAULT_OPTIONS, state)
      expect(state.warnedNoQuota).toBe(false)
    } finally {
      error.mockRestore()
    }
  })

  test("logs a stale quota and a failed pass when debug is on", async () => {
    const error = spyOn(console, "error").mockImplementation(() => {})
    try {
      const options = { ...DEFAULT_OPTIONS, debug: true }
      const stale = fakeContext(async () => ({
        snapshot: { providers: [{ providerId: "opencode-go", okAtMs: 0, rows: [{ type: "quota", window: "five_hour", percentRemaining: 50 }] }] },
      }))
      const state = { running: false, stopped: false, warnedNoQuota: false }
      await runTick(createEngine(stale, options, directory, directory), options, state)
      expect(error).toHaveBeenCalledWith("[handover]", "the quota snapshot is stale; not handing over")

      const broken = {
        ...fakeContext(async () => ({
          snapshot: { providers: [{ providerId: "opencode-go", okAtMs: Date.now(), rows: [{ type: "quota", window: "five_hour", percentRemaining: 8 }] }] },
        })),
        session: { list: async () => Promise.reject(new Error("boom")) },
      } as unknown as PluginContext
      await runTick(createEngine(broken, options, directory, directory), options, state)
      expect(error).toHaveBeenCalledWith("[handover]", "tick failed", expect.any(Error))
    } finally {
      error.mockRestore()
    }
  })

  test("does nothing while a pass is running or the plugin stopped", async () => {
    const ctx = fakeContext(async () => ({ snapshot: {} }))
    const engine = createEngine(ctx, DEFAULT_OPTIONS, directory, directory)
    await runTick(engine, DEFAULT_OPTIONS, { running: true, stopped: false, warnedNoQuota: false })
    await runTick(engine, DEFAULT_OPTIONS, { running: false, stopped: true, warnedNoQuota: false })
  })
})
