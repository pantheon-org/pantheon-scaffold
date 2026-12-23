import type { ProcessResult, RunOptions } from "../types"

/** Runs a program with Bun and collects its output; `code` is -1 when it cannot start or times out. */
export const runProcess = async (args: readonly string[], options: RunOptions): Promise<ProcessResult> => {
  try {
    const child = Bun.spawn([...args], {
      cwd: options.cwd,
      env: options.env === undefined ? undefined : { ...options.env },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "ignore",
      timeout: options.timeoutMs,
    })
    const [stdout, code] = await Promise.all([new Response(child.stdout).text(), child.exited])
    return { code: child.signalCode ? -1 : code, stdout }
  } catch {
    return { code: -1, stdout: "" }
  }
}
