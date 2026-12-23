/** The `command` of a shell tool's input, or `undefined` when there is none. */
export const shellCommand = (toolInput: unknown): string | undefined => {
  if (typeof toolInput !== "object" || toolInput === null) return undefined
  const { command } = toolInput as Record<string, unknown>
  return typeof command === "string" ? command : undefined
}
