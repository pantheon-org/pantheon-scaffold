import { describe, expect, test } from "bun:test"

import { shellCommand } from "./shell-command"

describe("shellCommand", () => {
  test("reads the command of a shell tool's input", () => {
    expect(shellCommand({ command: "ls" })).toBe("ls")
  })

  test("reads nothing from anything else", () => {
    expect(shellCommand({})).toBeUndefined()
    expect(shellCommand({ command: 1 })).toBeUndefined()
    expect(shellCommand(null)).toBeUndefined()
  })
})
