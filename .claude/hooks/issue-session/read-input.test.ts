import { describe, expect, test } from "bun:test"

import { readInput } from "./read-input"

describe("readInput", () => {
  test("reads a hook payload", () => {
    const text = '{"session_id":"s","cwd":"/w","hook_event_name":"Stop","extra":1}'
    expect(readInput(text)).toMatchObject({ session_id: "s", cwd: "/w", hook_event_name: "Stop" })
  })

  test("rejects anything without the common fields", () => {
    expect(readInput("nope")).toBeUndefined()
    expect(readInput("null")).toBeUndefined()
    expect(readInput('{"session_id":"s","cwd":"/w"}')).toBeUndefined()
  })
})
