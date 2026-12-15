/**
 * The OpenCode adapter.
 *
 * On a timer it reads the OpenCode Go allowance from the quota plugin and, once a window is at or
 * past the threshold, writes a handover for every session that is still running. It also registers
 * the tools the `session-handover` skill uses to write, list and close notes, and a `/handover`
 * command for writing one on demand.
 *
 * The document format, the store and the redaction live under `core/` and know nothing about
 * OpenCode: another harness bundles `core/` and replaces this file and its neighbours.
 */

import { isAbsolute, join, relative } from "node:path"

import { completeNote, listSummaries } from "../core/store.js"
import { readOptions } from "./config.js"
import { Engine } from "./engine.js"
import type { PluginContext, SessionInfoLike, ToolDefinition } from "./types.js"

export default {
  id: "pantheon.handover",
  async setup(ctx: PluginContext): Promise<() => void> {
    const options = readOptions(ctx.options)
    if (!options.enabled) return () => {}

    const root = ctx.location.directory
    const directory = isAbsolute(options.directory) ? options.directory : join(root, options.directory)
    const engine = new Engine(ctx, options, directory, root)
    let stopped = false
    let running = false
    let warnedNoQuota = false

    const log = (...args: unknown[]): void => {
      if (options.debug) console.error("[handover]", ...args)
    }

    async function tick(): Promise<void> {
      if (running || stopped) return
      running = true
      try {
        const result = await engine.tick()
        if (result.outcome === "no-quota") {
          if (!warnedNoQuota) {
            warnedNoQuota = true
            console.error(
              "[handover] no quota source: add @slkiser/opencode-quota to opencode.jsonc before " +
                "this plugin. Automatic handovers are off; /handover and the tools still work.",
            )
          }
        } else {
          warnedNoQuota = false
        }
        if (result.outcome === "stale-quota") log("the quota snapshot is stale; not handing over")
        for (const path of result.paths) log(`wrote ${path}`)
      } catch (error) {
        log("tick failed", error)
      } finally {
        running = false
      }
    }

    await ctx.tool.transform((editor) => {
      editor.namespace({
        name: "handover",
        description:
          "Session handovers: notes in .context/handovers that let another session or another agent pick the work up.",
      })
      editor.add(writeTool(ctx, engine))
      editor.add(listTool(directory))
      editor.add(completeTool(directory))
    })

    await ctx.command.transform((editor) => {
      editor.add({
        name: "handover",
        description: "Write a handover note for this session now",
        execute: async ({ sessionID }) => {
          const session = await ctx.session.get({ sessionID })
          const note = await engine.writeFor(session, undefined, "command")
          await ctx.session
            .synthetic({ sessionID, text: `Handover written: ${displayPath(root, note.path)}` })
            .catch(() => {})
        },
      })
    })

    const timer = setInterval(() => void tick(), options.pollMs)
    timer.unref?.()
    void tick()

    return () => {
      stopped = true
      clearInterval(timer)
    }
  },
}

function writeTool(ctx: PluginContext, engine: Engine): ToolDefinition {
  return {
    name: "write",
    description:
      "Write or refresh this session's handover note in .context/handovers now, whatever the quota says. " +
      "The note quotes the last exchange and records the pending todos, changed files and commands run.",
    input: {
      type: "object",
      properties: { reason: { type: "string", description: "Why the note is being written, recorded in it." } },
      additionalProperties: false,
    },
    options: { namespace: "handover", codemode: true },
    execute: async (input, context) => {
      if (!context.sessionID) return { content: "No session on this tool call." }
      const session = await ctx.session.get({ sessionID: context.sessionID })
      const note = await engine.writeFor(session, undefined, "manual")
      const why = typeof input.reason === "string" && input.reason.trim() ? ` (${input.reason.trim()})` : ""
      return { content: `Handover written${why}: ${note.path}` }
    },
  }
}

function listTool(directory: string): ToolDefinition {
  return {
    name: "list",
    description: "List the handover notes in .context/handovers, open ones by default.",
    input: {
      type: "object",
      properties: { status: { type: "string", enum: ["open", "completed", "all"] } },
      additionalProperties: false,
    },
    options: { namespace: "handover", codemode: true },
    execute: async (input) => {
      const status = input.status === "completed" || input.status === "all" ? input.status : "open"
      const notes = await listSummaries(directory, status)
      if (!notes.length) return { content: `No ${status === "all" ? "" : `${status} `}handovers in ${directory}.` }
      const lines = notes.map(
        (note) =>
          `- ${note.id} · ${note.status} · ${note.created ?? "no date"} · ${note.title ?? "(untitled)"} · ${note.path}`,
      )
      return { content: `${notes.length} handover(s):\n${lines.join("\n")}` }
    },
  }
}

function completeTool(directory: string): ToolDefinition {
  return {
    name: "complete",
    description:
      "Close a handover note by flipping its status from open to completed. Only call it once every " +
      "next step is done or dropped with a reason, and say what finished it.",
    input: {
      type: "object",
      properties: {
        id: { type: "string", description: "The handover id, as written in its front matter." },
        summary: { type: "string", description: "What finished the work, in one sentence." },
        evidence: {
          type: "array",
          items: { type: "string" },
          description: "Commands, pull requests or paths that show it is done.",
        },
      },
      required: ["id", "summary"],
      additionalProperties: false,
    },
    options: { namespace: "handover", codemode: true },
    execute: async (input, context) => {
      const id = typeof input.id === "string" ? input.id.trim() : ""
      const summary = typeof input.summary === "string" ? input.summary.trim() : ""
      if (!id || !summary) return { content: "Both `id` and `summary` are required." }
      const evidence = Array.isArray(input.evidence) ? input.evidence.map(String) : undefined
      const result = await completeNote({
        directory,
        id,
        record: {
          at: new Date().toISOString(),
          by: context.agent ? `agent:${context.agent}` : "agent",
          summary,
          evidence,
        },
      })
      if (!result) return { content: `No handover with id ${id} in ${directory}.` }
      if (!result.changed) return { content: `${id} was already completed; nothing changed.` }
      return { content: `Closed ${id}: ${result.note.path}` }
    },
  }
}

function displayPath(root: string, path: string): string {
  const relativePath = relative(root, path)
  return relativePath.startsWith("..") ? path : relativePath
}
