import { afterEach, beforeEach, describe, expect, spyOn, test } from "bun:test"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import type { PluginContext, ToolDefinition, ToolEditor } from "../types"
import { setup } from "./setup"

let directory: string

beforeEach(async () => {
  directory = await mkdtemp(join(tmpdir(), "handover-plugin-"))
})

afterEach(async () => {
  await rm(directory, { recursive: true, force: true })
})

const session = {
  id: "ses_abc",
  title: "Fix the doctor verdict",
  time: { created: 0, updated: Date.now(), busy: Date.now() },
  location: { directory },
}

const fakeContext = (options: Record<string, unknown> = {}, failSynthetic = false): {
  ctx: PluginContext
  tools: ToolDefinition[]
  commands: Array<{ name: string; execute: (input: { sessionID: string }) => Promise<void> }>
  synthetic: string[]
  namespace: string[]
} => {
  const tools: ToolDefinition[] = []
  const commands: Array<{ name: string; execute: (input: { sessionID: string }) => Promise<void> }> = []
  const synthetic: string[] = []
  const namespace: string[] = []
  const ctx = {
    location: { directory },
    options: { pollMs: 60_000, ...options },
    rpc: () => ({
      snapshot: async () => ({
        snapshot: {
          providers: [
            {
              providerId: "opencode-go",
              okAtMs: Date.now(),
              rows: [{ type: "quota", window: "five_hour", percentRemaining: 50 }],
            },
          ],
        },
      }),
    }),
    session: {
      list: async () => ({ data: [session] }),
      get: async () => session,
      context: async () => [{ type: "user", text: "Work" }],
      synthetic: async (input: { text: string }) => {
        if (failSynthetic) throw new Error("synthetic failed")
        synthetic.push(input.text)
      },
    },
    storage: { get: async () => undefined, set: async () => {}, remove: async () => {} },
    vcs: { get: async () => ({ data: { branch: { current: "main" } } }) },
    tool: {
      transform: async (callback: (editor: ToolEditor) => void) => {
        callback({
          namespace: (input) => namespace.push(input.name),
          add: (tool) => tools.push(tool),
        })
        return { dispose: async () => {} }
      },
    },
    command: {
      transform: async (callback: (editor: { add: (command: never) => void }) => void) => {
        callback({ add: (command) => commands.push(command) })
        return { dispose: async () => {} }
      },
    },
  } as unknown as PluginContext
  return { ctx, tools, commands, synthetic, namespace }
}

describe("setup", () => {
  test("does nothing when the plugin is disabled", async () => {
    const { ctx, tools } = fakeContext({ enabled: false })
    const stop = await setup(ctx)
    expect(tools).toHaveLength(0)
    stop()
  })

  test("registers the tools and the command, and writes a note for the command", async () => {
    const { ctx, tools, commands, synthetic, namespace } = fakeContext()
    const stop = await setup(ctx)
    try {
      expect(namespace).toEqual(["handover"])
      expect(tools.map((tool) => tool.name)).toEqual(["write", "list", "complete"])
      expect(commands.map((command) => command.name)).toEqual(["handover"])
      await commands[0].execute({ sessionID: "ses_abc" })
      expect(synthetic[0]).toContain("Handover written:")
      const listed = await tools[1].execute({}, {})
      expect(listed.content).toContain("1 handover(s)")
    } finally {
      stop()
    }
  })

  test("uses an absolute notes directory as given", async () => {
    const { ctx, tools } = fakeContext({ directory })
    const stop = await setup(ctx)
    try {
      const written = await tools[0].execute({}, { sessionID: "ses_abc" })
      expect(written.content).toContain(directory)
    } finally {
      stop()
    }
  })

  test("ignores a failed synthetic message and lets the timer tick", async () => {
    const original = globalThis.setInterval
    let callback: (() => void) | undefined
    globalThis.setInterval = ((handler: () => void) => {
      callback = handler
      return { unref: () => {} } as unknown as ReturnType<typeof setInterval>
    }) as typeof setInterval
    try {
      const { ctx, commands } = fakeContext({}, true)
      const stop = await setup(ctx)
      try {
        await commands[0].execute({ sessionID: "ses_abc" })
        expect(callback).toBeFunction()
        callback?.()
        await Promise.resolve()
      } finally {
        stop()
      }
    } finally {
      globalThis.setInterval = original
    }
  })

  test("logs to stderr only when debug is on", async () => {
    const error = spyOn(console, "error").mockImplementation(() => {})
    try {
      const { ctx } = fakeContext({ debug: true })
      const stop = await setup(ctx)
      stop()
      expect(error).not.toHaveBeenCalled()
    } finally {
      error.mockRestore()
    }
  })
})
