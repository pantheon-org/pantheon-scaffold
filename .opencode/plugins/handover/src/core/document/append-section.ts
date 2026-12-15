/** Append a section, replacing the one of that name so a close is idempotent. */
export const appendSection = (text: string, title: string, content: string[]): string => {
  const pattern = new RegExp(`\\n## ${title}\\r?\\n[\\s\\S]*?(?=\\n## [A-Z]|$)`)
  const stripped = text.replace(pattern, "")
  return `${stripped.trimEnd()}\n\n## ${title}\n\n${content.join("\n")}\n`
}
