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
import { isAbsolute, join } from "node:path"

import { readOptions } from "../config"
import { createEngine, writeFor } from "../engine"
import { completeTool, listTool, writeTool } from "../tools"
import type { PluginContext } from "../types"
import { displayPath } from "./display-path"
import { runTick, type TickState } from "./run-tick"

export const setup = async (ctx: PluginContext): Promise<() => void> => {
  const options = readOptions(ctx.options)
  if (!options.enabled) return () => {}

  const root = ctx.location.directory
  const directory = isAbsolute(options.directory) ? options.directory : join(root, options.directory)
  const engine = createEngine(ctx, options, directory, root)
  const state: TickState = { running: false, stopped: false, warnedNoQuota: false }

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
        const note = await writeFor(engine, session, undefined, "command")
        await ctx.session
          .synthetic({ sessionID, text: `Handover written: ${displayPath(root, note.path)}` })
          .catch(() => {})
      },
    })
  })

  const timer = setInterval(() => void runTick(engine, options, state), options.pollMs)
  timer.unref?.()
  void runTick(engine, options, state)

  return () => {
    state.stopped = true
    clearInterval(timer)
  }
}
