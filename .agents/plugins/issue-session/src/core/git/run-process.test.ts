import { describe, expect, test } from "bun:test"

import { runProcess } from "./run-process"

describe("runProcess", () => {
  test("returns the exit code and the output", async () => {
    expect(await runProcess(["sh", "-c", "printf hi; exit 3"], { cwd: "/" })).toEqual({ code: 3, stdout: "hi" })
  })

  test("passes the environment it is given", async () => {
    const result = await runProcess(["sh", "-c", 'printf "$X"'], { cwd: "/", env: { X: "y", PATH: process.env.PATH } })
    expect(result.stdout).toBe("y")
  })

  test("reports -1 for a program that cannot start or that times out", async () => {
    expect((await runProcess(["/no/such/program"], { cwd: "/" })).code).toBe(-1)
    expect((await runProcess(["sleep", "5"], { cwd: "/", timeoutMs: 50 })).code).toBe(-1)
  })
})
