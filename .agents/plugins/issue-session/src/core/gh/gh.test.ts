import { describe, expect, test } from "bun:test"

import { fakeRun } from "../git/fake-run"
import { prForBranch } from "./pr-for-branch"
import { prView } from "./pr-view"
import { runGh } from "./run-gh"

const ok = (stdout: string) => ({ code: 0, stdout })

describe("runGh", () => {
  test("runs gh with the environment it was given", async () => {
    const run = fakeRun({ "gh auth status": ok("fine") })
    expect(await runGh(run, ["auth", "status"], "/w", { GH_TOKEN: "x" })).toEqual(ok("fine"))
    expect(run.calls).toHaveLength(1)
  })

  test("retries once without GH_TOKEN when it is set and the call fails", async () => {
    const run = fakeRun({})
    await runGh(run, ["auth", "status"], "/w", { GH_TOKEN: "stale", HOME: "/h" })
    expect(run.calls).toHaveLength(2)
    expect(run.calls[1]?.options.env).toEqual({ HOME: "/h" })
  })

  test("does not retry when GH_TOKEN is not set", async () => {
    const run = fakeRun({})
    await runGh(run, ["auth", "status"], "/w", { HOME: "/h" })
    expect(run.calls).toHaveLength(1)
  })
})

describe("prForBranch", () => {
  const key = "gh pr list --head feat/1-a --state all --json number,state --limit 1"

  test("reads the newest PR for a branch", async () => {
    const run = fakeRun({ [key]: ok('[{"number":12,"state":"OPEN"}]') })
    expect(await prForBranch(run, "/w", "feat/1-a", {})).toEqual({ pr: 12, state: "OPEN" })
  })

  test("reads none when there is no PR, the output is not a list or gh fails", async () => {
    expect(await prForBranch(fakeRun({ [key]: ok("[]") }), "/w", "feat/1-a", {})).toBeUndefined()
    expect(await prForBranch(fakeRun({ [key]: ok('{"x":1}') }), "/w", "feat/1-a", {})).toBeUndefined()
    expect(await prForBranch(fakeRun({ [key]: ok('[{"number":"x"}]') }), "/w", "feat/1-a", {})).toBeUndefined()
    expect(await prForBranch(fakeRun({ [key]: ok("not json") }), "/w", "feat/1-a", {})).toBeUndefined()
    expect(await prForBranch(fakeRun({}), "/w", "feat/1-a", {})).toBeUndefined()
  })
})

describe("prView", () => {
  const key = "gh pr view 12 --json state,headRefOid"

  test("reads a PR's state and head commit", async () => {
    const run = fakeRun({ [key]: ok('{"state":"MERGED","headRefOid":"abc"}') })
    expect(await prView(run, "/w", 12, {})).toEqual({ state: "MERGED", headOid: "abc" })
  })

  test("reads none for an unknown state, a missing commit, bad output or a failure", async () => {
    expect(await prView(fakeRun({ [key]: ok('{"state":"DRAFT","headRefOid":"abc"}') }), "/w", 12, {})).toBeUndefined()
    expect(await prView(fakeRun({ [key]: ok('{"state":"OPEN"}') }), "/w", 12, {})).toBeUndefined()
    expect(await prView(fakeRun({ [key]: ok("null") }), "/w", 12, {})).toBeUndefined()
    expect(await prView(fakeRun({ [key]: ok("nope") }), "/w", 12, {})).toBeUndefined()
    expect(await prView(fakeRun({}), "/w", 12, {})).toBeUndefined()
  })
})
