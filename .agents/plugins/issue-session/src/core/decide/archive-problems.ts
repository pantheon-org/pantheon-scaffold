import type { Binding } from "../types"
import type { ArchiveFacts } from "./archive-verdict"

/** Every reason, other than `.context/`, that the session cannot be archived yet. */
export const archiveProblems = (facts: ArchiveFacts, binding: Binding): string[] => {
  const problems: string[] = []
  if (binding.pr === undefined) problems.push(`no pull request is known for #${binding.issue}.`)
  else if (!facts.pr) problems.push(`could not read pull request #${binding.pr} (gh failed).`)
  else if (facts.pr.state === "OPEN") problems.push(`pull request #${binding.pr} is not merged yet.`)
  else if (facts.pr.state === "CLOSED") problems.push(`pull request #${binding.pr} was closed without a merge: ask the user.`)
  if (facts.dirty === undefined) problems.push("git status failed, so uncommitted work cannot be ruled out.")
  else if (facts.dirty) problems.push("the worktree has uncommitted changes.")
  const mergedHead = facts.pr !== undefined && facts.head !== undefined && facts.head === facts.pr.headOid
  if (!mergedHead && facts.notOnRemotes === undefined) problems.push("could not tell whether every commit is pushed.")
  else if (!mergedHead && (facts.notOnRemotes ?? 0) > 0) {
    const count = facts.notOnRemotes ?? 0
    problems.push(`${count} commit${count === 1 ? "" : "s"} on no remote branch.`)
  }
  return problems
}
