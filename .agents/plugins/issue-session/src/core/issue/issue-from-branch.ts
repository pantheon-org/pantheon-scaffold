/**
 * The issue a branch is for: `<type>/<N>-<slug>` with a type from the repository's list, or the
 * desktop app's own `claude/<N>-<slug>-<suffix>`, which a session renames before its first push.
 */
export const issueFromBranch = (branch: string, types: readonly string[]): number | undefined => {
  const match = /^([a-z]+)\/(\d+)-[^/]+$/.exec(branch)
  if (!match) return undefined
  const [, type, issue] = match
  if (type !== "claude" && !types.includes(type ?? "")) return undefined
  return Number(issue)
}
