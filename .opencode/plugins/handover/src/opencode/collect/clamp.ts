export const clamp = (text: string | undefined, maximum: number): string | undefined => {
  if (!text) return undefined
  const trimmed = text.trim()
  if (trimmed.length <= maximum) return trimmed
  return `${trimmed.slice(0, maximum).trimEnd()}\n\n[truncated at ${maximum} characters]`
}
