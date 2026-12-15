import { describe, expect, test } from "bun:test"

import { yamlValue } from "./yaml-value"

describe("yamlValue", () => {
  test("renders scalars, nested maps and arrays", () => {
    expect(yamlValue("plain", 0)).toBe("plain")
    expect(yamlValue(92, 0)).toBe("92")
    expect(yamlValue(true, 0)).toBe("true")
    expect(yamlValue(null, 0)).toBe("null")
    expect(yamlValue([], 0)).toBe("[]")
    expect(yamlValue({}, 0)).toBe("{}")
    expect(yamlValue(["a", "b: c"], 0)).toBe('[a, "b: c"]')
    expect(yamlValue([{ a: 1 }], 0)).toBe('["{\\"a\\":1}"]')
    expect(yamlValue({ a: { b: 1 } }, 0)).toBe("\na:\n  b: 1")
    expect(yamlValue(Symbol("x"), 0)).toBe('"Symbol(x)"')
  })
})
