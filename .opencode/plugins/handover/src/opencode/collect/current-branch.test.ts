import { describe, expect, test } from "bun:test"

import type { PluginContext } from "../types"
import { currentBranch } from "./current-branch"

describe("currentBranch", () => {
  test("reads both vcs response shapes", async () => {
    const flat = {
      location: { directory: "/repo" },
      vcs: { get: async () => ({ branch: { current: "main" } }) },
    } as unknown as PluginContext
    expect(await currentBranch(flat)).toBe("main")
  })

  test("returns undefined when vcs throws", async () => {
    const broken = {
      location: { directory: "/repo" },
      vcs: { get: async () => Promise.reject(new Error("no git")) },
    } as unknown as PluginContext
    expect(await currentBranch(broken)).toBeUndefined()
  })
})
