import type { MessagePart } from "../types"
import { MODIFYING_TOOLS, SHELL_TOOLS, TODO_TOOLS } from "./constants"

export const recordTool = (
  part: MessagePart,
  into: {
    files: string[]
    commands: string[]
    pushTodos: (todos: Array<{ content: string; status: string }>) => void
  },
): void => {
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
