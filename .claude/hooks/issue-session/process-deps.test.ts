import { describe, expect, test } from "bun:test"

import { runProcess } from "../../../.agents/plugins/issue-session/src/core/git/run-process"
import { processDeps } from "./process-deps"

describe("processDeps", () => {
  test("wires the real process", () => {
    const deps = processDeps()
    expect(deps.run).toBe(runProcess)
    expect(deps.env).toBe(process.env)
    expect(typeof deps.stdin).toBe("function")
    deps.stdout("")
    deps.stderr("")
  })
})
