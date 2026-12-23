import { runProcess } from "../../../.agents/plugins/issue-session/src/core/git/run-process"
import type { MainDeps } from "./main"

/** The real process: Bun's stdin, the process's stdout and stderr, its environment and a real runner. */
export const processDeps = (): MainDeps => ({
  run: runProcess,
  env: process.env,
  stdin: Bun.stdin.text.bind(Bun.stdin),
  stdout: process.stdout.write.bind(process.stdout),
  stderr: process.stderr.write.bind(process.stderr),
})
