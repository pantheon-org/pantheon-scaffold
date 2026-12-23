/** The issue a session title starts with, as `#N`. */
export const issueFromTitle = (title: string | undefined): number | undefined => {
  const match = /^\s*#(\d+)(?![\w])/.exec(title ?? "")
  return match ? Number(match[1]) : undefined
}
