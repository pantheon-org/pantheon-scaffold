import type { HandoverFacts } from "../../core/types"
import type { HandoverOptions } from "../config"
import type { MessageLike } from "../types"
import { clamp } from "./clamp"
import { clampedList } from "./clamped-list"
import { dedupe } from "./dedupe"
import { recordTool } from "./record-tool"
import { stateLines } from "./state-lines"

export const factsFrom = (messages: MessageLike[], options: HandoverOptions): HandoverFacts => {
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
