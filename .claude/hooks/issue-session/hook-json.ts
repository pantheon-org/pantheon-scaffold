/** The `hookSpecificOutput` document for `event`, or `undefined` when there is nothing to say. */
export const hookJson = (
  event: string,
  fields: { readonly additionalContext?: string; readonly sessionTitle?: string },
): string | undefined => {
  const output: Record<string, string> = {}
  if (fields.additionalContext) output.additionalContext = fields.additionalContext
  if (fields.sessionTitle) output.sessionTitle = fields.sessionTitle
  if (Object.keys(output).length === 0) return undefined
  return JSON.stringify({ hookSpecificOutput: { hookEventName: event, ...output } })
}
