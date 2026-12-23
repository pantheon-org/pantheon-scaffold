/**
 * The Claude Code hook entry. `.claude/settings.json` runs it for every hook event this plugin
 * handles; it reads the event from stdin and takes no argument.
 */
import { processDeps } from "./process-deps"
import { run } from "./run"
import type { ClaudeDeps } from "./types"

/** What `main` reads and writes, injected so a test can drive it. */
export interface MainDeps extends ClaudeDeps {
  readonly stdin: () => Promise<string>
  readonly stdout: (text: string) => void
  readonly stderr: (text: string) => void
}

/** Runs one hook call against `deps` and returns the exit code the process should end with. */
export const main = async (deps: MainDeps = processDeps()): Promise<number> => {
  const result = await run(await deps.stdin(), deps)
  if (result.stdout) deps.stdout(result.stdout)
  if (result.stderr) deps.stderr(`${result.stderr}\n`)
  return result.exitCode
}

if (import.meta.main) process.exit(await main())
