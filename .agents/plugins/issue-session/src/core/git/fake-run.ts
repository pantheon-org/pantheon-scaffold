import type { ProcessResult, Run, RunOptions } from "../types"

/** A test double for `Run`: answers by the joined arguments and records every call. */
export const fakeRun = (
  answers: Readonly<Record<string, ProcessResult>>,
): Run & { readonly calls: { args: string[]; options: RunOptions }[] } => {
  const calls: { args: string[]; options: RunOptions }[] = []
  const run = async (args: readonly string[], options: RunOptions): Promise<ProcessResult> => {
    calls.push({ args: [...args], options })
    return answers[args.join(" ")] ?? { code: 1, stdout: "" }
  }
  return Object.assign(run, { calls })
}
