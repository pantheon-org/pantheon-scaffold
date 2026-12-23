import type { BranchAction } from "../types"
import { optionValue } from "./option-value"

/** The branch one `git` subcommand creates or renames to, given the words after it. */
export const branchOf = (subcommand: string, args: readonly string[]): Omit<BranchAction, "dir"> | undefined => {
  if (subcommand === "switch") {
    const branch = optionValue(args, ["-c", "-C", "--create", "--force-create"])
    return branch ? { kind: "branch", verb: "create", branch } : undefined
  }
  if (subcommand === "checkout") {
    const branch = optionValue(args, ["-b", "-B"])
    return branch ? { kind: "branch", verb: "create", branch } : undefined
  }
  if (subcommand === "branch") {
    if (!args.some((arg) => ["-m", "-M", "--move"].includes(arg))) return undefined
    const branch = args.filter((arg) => !arg.startsWith("-")).at(-1)
    return branch ? { kind: "branch", verb: "rename", branch } : undefined
  }
  if (subcommand === "worktree" && args[0] === "add") {
    const branch = optionValue(args.slice(1), ["-b", "-B"])
    return branch ? { kind: "branch", verb: "worktree", branch } : undefined
  }
  return undefined
}
