import { describe, expect, test } from "bun:test"

import { withTimeout } from "./with-timeout"

describe("withTimeout", () => {
  test("resolves with the promise when it answers in time", async () => {
    await expect(withTimeout(Promise.resolve("ok"), 100)).resolves.toBe("ok")
  })

  test("rejects with the promise's error", async () => {
    await expect(withTimeout(Promise.reject(new Error("boom")), 100)).rejects.toThrow("boom")
  })

  test("rejects when the promise does not answer in time", async () => {
    const never = new Promise<string>(() => {})
    await expect(withTimeout(never, 5)).rejects.toThrow("timed out")
  })
})
