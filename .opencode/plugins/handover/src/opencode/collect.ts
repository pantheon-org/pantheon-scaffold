/**
 * Turn a live session into the facts a handover records.
 *
 * The note is written without a model call: at the point it matters, the allowance is nearly
 * spent, and a summary would cost the very tokens the note exists to save. So the collection is
 * mechanical — the first request, the last exchange, the recorded todos, the files a tool
 * changed, the commands that ran — and the transcript stays the full record.
 */

import { isAbsolute, relative } from "node:path"

import { redactSecrets } from "../core/redact.js"
import type { HandoverFacts, HandoverSession } from "../core/document.js"
import type { HandoverOptions } from "./config.js"
import type { MessageLike, MessagePart, PluginContext, SessionInfoLike } from "./types.js"

export interface CollectedHandover {
  session: HandoverSession
  facts: HandoverFacts
  messages: number
}

const MODIFYING_TOOLS = new Set([
  "edit",
  "write",
  "multiedit",
  "multi_edit",
  "patch",
  "apply_patch",
  "applypatch",
  "str_replace",
  "str_replace_editor",
  "create_file",
  "notebookedit",
  "notebook_edit",
])

const SHELL_TOOLS = new Set(["bash", "shell", "run_command", "execute_command"])

const TODO_TOOLS = new Set(["todowrite", "todo", "todos", "write_todos", "update_todos"])

export async function collectHandover(
  ctx: PluginContext,
  session: SessionInfoLike,
  options: HandoverOptions,
): Promise<CollectedHandover> {
  const messages = await readMessages(ctx, session.id)
  const facts = factsFrom(messages, options)
  const factsWithSession = {
    ...facts,
    state: withRunningNote(facts.state, isBusy(session, Date.now(), options.busyMaxAgeMs)),
  }
  const sessionInfo = await sessionHeader(ctx, session)
  if (options.redact && sessionInfo.title) sessionInfo.title = redactSecrets(sessionInfo.title)
  factsWithSession.files = localPaths(factsWithSession.files, sessionInfo.directory)
  return {
    session: sessionInfo,
    facts: options.redact ? redactFacts(factsWithSession) : factsWithSession,
    messages: messages.length,
  }
}

export function isBusy(session: SessionInfoLike, now: number, maxAgeMs: number): boolean {
  const busy = session.time?.busy
  if (typeof busy !== "number" || !Number.isFinite(busy)) return false
  if (session.time?.archived) return false
  const idle = session.time?.idle
  if (typeof idle === "number" && busy <= idle) return false
  return now - busy <= maxAgeMs
}

async function readMessages(ctx: PluginContext, sessionID: string): Promise<MessageLike[]> {
  try {
    return (await ctx.session.context({ sessionID })) ?? []
  } catch {
    return []
  }
}

function factsFrom(messages: MessageLike[], options: HandoverOptions): HandoverFacts {
  let mission: string | undefined
  let lastUser: string | undefined
  let lastAssistant: string | undefined
  let outcome: string | undefined
  let failure: string | undefined
  let todos: Array<{ content: string; status: string }> = []
  let sawTodos = false
  const files: string[] = []
  const commands: string[] = []

  for (const message of messages) {
    if (message.type === "user" && typeof message.text === "string") {
      mission ??= message.text
      lastUser = message.text
      continue
    }

    if (message.type === "idle") {
      if (message.outcome) outcome = message.outcome
      if (message.error?.message) failure = message.error.message
      continue
    }

    if (message.type !== "assistant") continue

    const texts: string[] = []
    for (const part of message.content ?? []) {
      if (part.type === "text" && part.text) {
        texts.push(part.text)
        continue
      }
      if (part.type !== "tool") continue
      recordTool(part, {
        files,
        commands,
        pushTodos: (next) => {
          sawTodos = true
          todos = next
        },
      })
    }
    if (texts.length) lastAssistant = texts.join("\n\n")
  }

  const state = stateLines({ lastUser, lastAssistant, outcome, failure })
  const nextSteps = sawTodos
    ? todos.filter((todo) => todo.status !== "completed").map((todo) => todo.content)
    : []
  if (sawTodos && !nextSteps.length) nextSteps.push("Verify the finished work and close this handover.")

  return {
    mission: clamp(mission, options.maxFieldChars),
    state: clamp(state, options.maxFieldChars),
    nextSteps: clampedList(nextSteps.slice(0, 20), 400),
    files: dedupe(files).slice(0, 40),
    commands: clampedList(commands.slice(-10), 300),
    questions: clampedList(failure ? [failure] : [], 600),
  }
}

function recordTool(
  part: MessagePart,
  into: {
    files: string[]
    commands: string[]
    pushTodos: (todos: Array<{ content: string; status: string }>) => void
  },
): void {
  const name = (part.name ?? "").toLowerCase()
  const input = part.state?.input ?? {}

  if (MODIFYING_TOOLS.has(name)) {
    for (const key of ["filePath", "file_path", "path", "file"]) {
      const value = input[key]
      if (typeof value === "string" && value.trim() && !value.includes("\n")) {
        into.files.push(value)
        break
      }
    }
  }

  if (SHELL_TOOLS.has(name)) {
    for (const key of ["command", "cmd"]) {
      const value = input[key]
      if (typeof value === "string" && value.trim()) {
        into.commands.push(value)
        break
      }
    }
  }

  if (TODO_TOOLS.has(name) && Array.isArray(input.todos)) {
    const todos = input.todos
      .filter((todo): todo is Record<string, unknown> => typeof todo === "object" && todo !== null)
      .map((todo) => ({
        content: String(todo.content ?? todo.text ?? ""),
        status: String(todo.status ?? "pending"),
      }))
      .filter((todo) => todo.content)
    if (todos.length) into.pushTodos(todos)
  }
}

function stateLines(input: {
  lastUser?: string
  lastAssistant?: string
  outcome?: string
  failure?: string
}): string {
  const lines: string[] = []
  if (input.lastUser) lines.push(`Last instruction from the user:`, "", quote(input.lastUser), "")
  if (input.lastAssistant) lines.push(`Last assistant message:`, "", quote(input.lastAssistant), "")
  if (input.outcome) lines.push(`The last execution ${input.outcome}.`)
  if (input.failure) lines.push(`The last error was: ${input.failure}`)
  if (!lines.length) lines.push("The session had no message the note could read.")
  return lines.join("\n").trim()
}

function withRunningNote(state: string | undefined, busy: boolean): string | undefined {
  if (!busy) return state
  const note = "The session was still running when this note was taken: the last message may be incomplete."
  return state ? `${state}\n\n${note}` : note
}

async function sessionHeader(ctx: PluginContext, session: SessionInfoLike): Promise<HandoverSession> {
  const directory = session.location?.directory ?? ctx.location.directory
  return {
    id: session.id,
    title: session.title,
    directory,
    branch: await currentBranch(ctx),
    outcome: session.outcome,
    agent: session.agent,
    model: session.model ? [session.model.providerID, session.model.id].filter(Boolean).join("/") : undefined,
    parent_id: session.parentID,
    transcript: `opencode --session ${session.id}`,
  }
}

async function currentBranch(ctx: PluginContext): Promise<string | undefined> {
  try {
    const info = await ctx.vcs.get({ directory: ctx.location.directory })
    return info?.data?.branch?.current ?? info?.branch?.current
  } catch {
    return undefined
  }
}

function redactFacts(facts: HandoverFacts): HandoverFacts {
  return {
    mission: redactSecrets(facts.mission ?? "") || undefined,
    state: redactSecrets(facts.state ?? "") || undefined,
    nextSteps: facts.nextSteps?.map((step) => redactSecrets(step)),
    files: facts.files,
    commands: facts.commands?.map((command) => redactSecrets(command)),
    questions: facts.questions?.map((question) => redactSecrets(question)),
  }
}

function quote(text: string): string {
  return text
    .trim()
    .split(/\r?\n/)
    .map((line) => `> ${line}`)
    .join("\n")
}

function clamp(text: string | undefined, maximum: number): string | undefined {
  if (!text) return undefined
  const trimmed = text.trim()
  if (trimmed.length <= maximum) return trimmed
  return `${trimmed.slice(0, maximum).trimEnd()}\n\n[truncated at ${maximum} characters]`
}

/** Paths inside the session directory, so the note reads like the diff a person would see. */
function localPaths(files: string[] | undefined, directory: string): string[] | undefined {
  if (!files) return files
  return files.map((file) => {
    if (!isAbsolute(file)) return file
    const relativePath = relative(directory, file)
    return relativePath && !relativePath.startsWith("..") ? relativePath : file
  })
}

function clampedList(values: string[], maximum: number): string[] {
  const result: string[] = []
  for (const value of values) {
    const clamped = clamp(value, maximum)
    if (clamped) result.push(clamped)
  }
  return result
}

function dedupe(values: string[]): string[] {
  return [...new Set(values)]
}
