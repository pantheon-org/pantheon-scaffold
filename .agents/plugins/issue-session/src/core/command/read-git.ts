import type { BranchAction } from "../types"
import { branchOf } from "./branch-of"

/** Global options of `git` that take a value, other than `-C`. */
const VALUED_GLOBALS = new Set(["-c", "--git-dir", "--work-tree", "--namespace", "--exec-path"])

/**
 * The branch a `git` command creates or renames to: `switch -c|-C`, `checkout -b|-B`,
 * `branch -m|-M`, `worktree add -b|-B`. `-C <dir>` is kept so the caller can read that directory.
 */
export const readGit = (words: readonly string[]): BranchAction | undefined => {
  if (words[0] !== "git") return undefined
  let dir: string | undefined
  let i = 1
  while (words[i]?.startsWith("-")) {
    const option = words[i] ?? ""
    if (option === "-C") dir = words[i + 1]
    i += option === "-C" || VALUED_GLOBALS.has(option) ? 2 : 1
  }
  const subcommand = words[i]
  if (subcommand === undefined) return undefined
  const action = branchOf(subcommand, words.slice(i + 1))
  if (!action) return undefined
  return dir === undefined ? action : { ...action, dir }
}
