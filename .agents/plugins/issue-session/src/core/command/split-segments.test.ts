import { describe, expect, test } from "bun:test"

import { splitSegments } from "./split-segments"

describe("splitSegments", () => {
  test("splits on &&, ||, ;, |, & and newlines", () => {
    expect(splitSegments("cd x && git switch -c a; echo b || true | cat & wait\nls")).toEqual([
      "cd x",
      "git switch -c a",
      "echo b",
      "true",
      "cat",
      "wait",
      "ls",
    ])
  })

  test("keeps separators inside quotes", () => {
    expect(splitSegments(`git commit -m "a && b; c" && echo 'x | y'`)).toEqual([
      `git commit -m "a && b; c"`,
      `echo 'x | y'`,
    ])
  })

  test("keeps an escaped separator", () => {
    expect(splitSegments("echo a \\; b")).toEqual(["echo a \\; b"])
  })

  test("drops empty segments", () => {
    expect(splitSegments(" ; ;; ")).toEqual([])
  })
})
