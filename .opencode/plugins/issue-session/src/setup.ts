/**
 * The OpenCode adapter (experimental: written against OpenCode's source, not run in OpenCode).
 * It refuses drift in `execute.before`, binds and renames in `execute.after`, the `title` and
 * `prompt` hooks, and adds the `issue_session_archive` tool. The decisions live in `core/`.
 */
import { DISABLE_VARIABLE } from "../../../../.agents/plugins/issue-session/src/core/constants"
import { runProcess } from "../../../../.agents/plugins/issue-session/src/core/git/run-process"
import type { SessionDeps } from "../../../../.agents/plugins/issue-session/src/core/types"
import { archiveTool } from "./archive-tool"
import { onExecuteAfter } from "./on-execute-after"
import { onExecuteBefore } from "./on-execute-before"
import { onPrompt } from "./on-prompt"
import { onTitle } from "./on-title"
import type { PluginContext } from "./types"

export const setup = async (
  ctx: PluginContext,
  deps: SessionDeps = { run: runProcess, env: process.env },
): Promise<() => void> => {
  if (deps.env[DISABLE_VARIABLE]) return () => {}
  await ctx.tool.hook("execute.before", (event) => onExecuteBefore(ctx, deps, event))
  await ctx.tool.hook("execute.after", (event) => onExecuteAfter(ctx, deps, event))
  await ctx.session.hook("title", (event) => onTitle(ctx, deps, event))
  await ctx.session.hook("prompt", (event) => onPrompt(ctx, deps, event))
  await ctx.tool.transform((editor) => editor.add(archiveTool(ctx, deps)))
  return () => {}
}
