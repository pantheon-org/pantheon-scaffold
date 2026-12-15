import { describe, expect, spyOn, test } from "bun:test"

import { DEFAULT_OPTIONS } from "../config"
import { log } from "./log"

describe("log", () => {
  test("writes to stderr only when debug is on", () => {
    const error = spyOn(console, "error").mockImplementation(() => {})
    try {
      log(DEFAULT_OPTIONS, "quiet")
      expect(error).not.toHaveBeenCalled()
      log({ ...DEFAULT_OPTIONS, debug: true }, "loud", 1)
      expect(error).toHaveBeenCalledWith("[handover]", "loud", 1)
    } finally {
      error.mockRestore()
    }
  })
})
