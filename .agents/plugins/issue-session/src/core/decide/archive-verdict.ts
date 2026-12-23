import type { Binding, PrState, Verdict } from "../types"
import { archiveProblems } from "./archive-problems"

/** What the archive gate reads before it lets a session go. `undefined` means a read failed. */
export interface ArchiveFacts {
  readonly binding: Binding | undefined
  readonly pr: { readonly state: PrState; readonly headOid: string } | undefined
  readonly head: string | undefined
  readonly dirty: boolean | undefined
  readonly notOnRemotes: number | undefined
  readonly contextFiles: readonly string[]
}

/**
 * Whether the session may be archived. It fails closed: every read that failed is a reason to
 * refuse. `.context/` files are listed once; archiving again with the same list goes through, and
 * `contextListed` is what the caller saves so it knows the list was shown.
 */
export const archiveVerdict = (facts: ArchiveFacts): { verdict: Verdict; contextListed?: string[] } => {
  if (!facts.binding) return { verdict: { allow: true } }
  const problems = archiveProblems(facts, facts.binding)
  const listed = facts.binding.contextListed ?? []
  const contextChanged = facts.contextFiles.length > 0 && facts.contextFiles.join("\n") !== listed.join("\n")
  if (contextChanged) {
    problems.push(
      `.context/ holds files that go with the worktree: ${facts.contextFiles.join(", ")}. Keep what matters elsewhere; if nothing does, archive again.`,
    )
  }
  if (problems.length === 0) return { verdict: { allow: true } }
  const reason = [
    `issue-session: not archiving yet (#${facts.binding.issue}).`,
    ...problems.map((problem) => `- ${problem}`),
    "Before archiving, also check whether a follow-up issue is left to file.",
  ].join("\n")
  return contextChanged
    ? { verdict: { allow: false, reason }, contextListed: [...facts.contextFiles] }
    : { verdict: { allow: false, reason } }
}
