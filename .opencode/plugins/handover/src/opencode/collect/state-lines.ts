import { quote } from "./quote"

export const stateLines = (input: {
  lastUser?: string
  lastAssistant?: string
  outcome?: string
  failure?: string
}): string => {
  const lines: string[] = []
  if (input.lastUser) lines.push(`Last instruction from the user:`, "", quote(input.lastUser), "")
  if (input.lastAssistant) lines.push(`Last assistant message:`, "", quote(input.lastAssistant), "")
  if (input.outcome) lines.push(`The last execution ${input.outcome}.`)
  if (input.failure) lines.push(`The last error was: ${input.failure}`)
  if (!lines.length) lines.push("The session had no message the note could read.")
  return lines.join("\n").trim()
}
