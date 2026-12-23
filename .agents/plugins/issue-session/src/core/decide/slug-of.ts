/** The words of an issue branch's slug: `feat/801-issue-session-plugin` gives `issue session plugin`. */
export const slugOf = (branch: string | undefined): string => {
  const match = /^[a-z]+\/\d+-(.+)$/.exec(branch ?? "")
  if (!match) return ""
  const slug = branch?.startsWith("claude/") ? (match[1] ?? "").replace(/-[0-9a-f]{6}$/, "") : (match[1] ?? "")
  return slug.replace(/-/g, " ")
}
