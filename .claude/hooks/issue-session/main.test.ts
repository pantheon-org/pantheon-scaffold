import { describe, expect, test } from "bun:test"
import { join } from "node:path"

import { fakeRun } from "../../../.agents/plugins/issue-session/src/core/git/fake-run"
import { main } from "./main"

describe("main", () => {
  test("writes the result and returns its exit code", async () => {
    const out: string[] = []
    const err: string[] = []
    const code = await main({
      run: fakeRun({}),
      env: {},
      stdin: async () => "not json",
      stdout: (text) => out.push(text),
      stderr: (text) => err.push(text),
    })
    expect(code).toBe(0)
    expect(out).toEqual([])
    expect(err.join("")).toContain("could not read the hook input")
  })

  test("runs as a process: an unreadable input exits 0", async () => {
    const child = Bun.spawn(["bun", join(import.meta.dir, "main.ts")], { stdin: new Blob(["{}"]), stderr: "pipe" })
    expect(await child.exited).toBe(0)
    expect(await new Response(child.stderr).text()).toContain("issue-session")
  })
})
