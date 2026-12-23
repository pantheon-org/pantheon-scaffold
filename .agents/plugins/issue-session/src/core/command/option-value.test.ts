import { describe, expect, test } from "bun:test"

import { optionValue } from "./option-value"

describe("optionValue", () => {
  test("reads --name value, -n value and --name=value", () => {
    expect(optionValue(["--head", "a"], ["--head", "-H"])).toBe("a")
    expect(optionValue(["x", "-H", "b"], ["--head", "-H"])).toBe("b")
    expect(optionValue(["--head=c"], ["--head", "-H"])).toBe("c")
  })

  test("returns undefined when absent or without a value", () => {
    expect(optionValue(["--fill"], ["--head"])).toBeUndefined()
    expect(optionValue(["--head"], ["--head"])).toBeUndefined()
  })
})
