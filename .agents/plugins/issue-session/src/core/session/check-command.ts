import { readCommand } from "../command/read-command"
import { checkAction } from "../decide/check-action"
import { currentBranch } from "../git/current-branch"
import type { SessionDeps, SessionFacts, Verdict } from "../types"

/**
 * Whether a shell command may run: the first segment that works on another issue's branch refuses
 * it. A `git -C <dir>` segment is read against the branch checked out in that directory.
 */
export const checkCommand = async (command: string, facts: SessionFacts, deps: SessionDeps): Promise<Verdict> => {
  if (!facts.binding) return { allow: true }
  for (const action of readCommand(command)) {
    const dir = action.kind === "branch" ? action.dir : undefined
    const branch = dir === undefined ? facts.branch : await currentBranch(deps.run, dir)
    const verdict = checkAction(action, { ...facts, currentBranch: branch })
    if (!verdict.allow) return verdict
  }
  return { allow: true }
}
