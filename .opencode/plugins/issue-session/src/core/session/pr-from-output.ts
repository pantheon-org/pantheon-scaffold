/** The number of the pull request URL a tool printed (`…/pull/<n>`), or `undefined`. */
export const prFromOutput = (toolResponse: unknown): number | undefined => {
  const text = typeof toolResponse === "string" ? toolResponse : JSON.stringify(toolResponse ?? "")
  const match = /\/pull\/(\d+)/.exec(text)
  return match ? Number(match[1]) : undefined
}
