import type { PrCreateAction, PrMergeAction } from "../types"
import { optionValue } from "./option-value"

/** `gh pr create` with the branch `--head` names, or `gh pr merge` with the PR it names. */
export const readGh = (words: readonly string[]): PrCreateAction | PrMergeAction | undefined => {
  if (words[0] !== "gh" || words[1] !== "pr") return undefined
  const args = words.slice(3)
  if (words[2] === "create") {
    const head = optionValue(args, ["--head", "-H"])
    return head === undefined ? { kind: "pr-create" } : { kind: "pr-create", head }
  }
  if (words[2] === "merge") {
    const target = args.find((arg) => !arg.startsWith("-"))
    const match = /(?:^|\/pull\/)(\d+)$/.exec(target ?? "")
    return match ? { kind: "pr-merge", pr: Number(match[1]) } : { kind: "pr-merge" }
  }
  return undefined
}
