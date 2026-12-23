import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { fakeRun } from "../../../../.agents/plugins/issue-session/src/core/git/fake-run"
import type { ProcessResult } from "../../../../.agents/plugins/issue-session/src/core/types"
import { fakeContext } from "./fake-context"
import plugin from "./plugin"
import { setup } from "./setup"

const ok = (stdout: string): ProcessResult => ({ code: 0, stdout })

let root = ""
let worktree = ""
let gitDir = ""
beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "issue-session-"))
  worktree = join(root, "w")
  gitDir = join(root, "git")
  await mkdir(join(worktree, ".github"), { recursive: true })
  await writeFile(join(worktree, ".github", "commit-types.txt"), "feat\nfix\n")
})
afterEach(async () => {
  await rm(root, { recursive: true, force: true })
})

const git = (branch: string, extra: Record<string, ProcessResult> = {}) =>
  fakeRun({
    "git rev-parse --path-format=absolute --git-common-dir": ok(`${gitDir}\n`),
    "git branch --show-current": ok(`${branch}\n`),
    ...extra,
  })
const bindingFile = (id = "s1") => join(gitDir, "issue-sessions", `${id}.json`)
const binding = async (id = "s1") => JSON.parse(await readFile(bindingFile(id), "utf8"))
const bind = async (record: object, id = "s1") => {
  await mkdir(join(gitDir, "issue-sessions"), { recursive: true })
  await writeFile(bindingFile(id), JSON.stringify({ blockers: [], titleOptOut: false, ...record }))
}

describe("the OpenCode plugin", () => {
  test("is the setup function under an id", () => {
    expect(plugin.id).toBe("pantheon.issue-session")
    expect(plugin.setup).toBe(setup)
  })

  test("registers nothing when turned off", async () => {
    const fake = fakeContext(worktree, {})
    const dispose = await setup(fake.ctx, { run: git("main"), env: { ISSUE_SESSION_DISABLE: "1" } })
    expect(Object.keys(fake.hooks)).toEqual([])
    dispose()
  })

  test("registers the four hooks and the archive tool", async () => {
    const fake = fakeContext(worktree, {})
    const dispose = await setup(fake.ctx, { run: git("main"), env: {} })
    dispose()
    expect(Object.keys(fake.hooks).sort()).toEqual([
      "session.prompt",
      "session.title",
      "tool.execute.after",
      "tool.execute.before",
    ])
    expect(fake.tools.map((tool) => tool.name)).toEqual(["issue_session_archive"])
  })
})

describe("execute.before", () => {
  test("throws to refuse a branch for another issue", async () => {
    await bind({ issue: 8, source: "branch" })
    const fake = fakeContext(worktree, { s1: { id: "s1" } })
    await setup(fake.ctx, { run: git("feat/8-plugin"), env: {} })
    const event = { tool: "shell", sessionID: "s1", input: { command: "git switch -c feat/9-other" } }
    expect(fake.fire("tool.execute.before", event)).rejects.toThrow("bound to #8")
  })

  test("checks a subagent against its parent's binding", async () => {
    await bind({ issue: 8, source: "branch" }, "parent")
    const fake = fakeContext(worktree, { child: { id: "child", parentID: "parent" } })
    await setup(fake.ctx, { run: git("feat/8-plugin"), env: {} })
    const event = { tool: "bash", sessionID: "child", input: { command: "git checkout -b fix/9-x" } }
    expect(fake.fire("tool.execute.before", event)).rejects.toThrow("bound to #8")
  })

  test("lets other tools, the bound issue and its own failures through", async () => {
    await bind({ issue: 8, source: "branch" })
    const fake = fakeContext(worktree, { s1: { id: "s1" } })
    await setup(fake.ctx, { run: git("feat/8-plugin"), env: {} })
    await fake.fire("tool.execute.before", { tool: "read", sessionID: "s1", input: {} })
    await fake.fire("tool.execute.before", { tool: "shell", sessionID: "s1", input: { command: "git switch -c feat/8-b" } })
    await fake.fire("tool.execute.before", { tool: "shell", sessionID: "s1", input: {} })
    const broken = fakeContext(worktree, {})
    const failing = async () => {
      throw new Error("git is gone")
    }
    await setup(broken.ctx, { run: failing, env: {} })
    await broken.fire("tool.execute.before", { tool: "shell", sessionID: "s1", input: { command: "git switch -c feat/9-x" } })
  })
})

describe("execute.after", () => {
  test("binds after an issue branch was created and renames the session at once", async () => {
    const fake = fakeContext(worktree, { s1: { id: "s1", title: "Plugin work" } })
    await setup(fake.ctx, { run: git("feat/8-plugin"), env: {} })
    await fake.fire("tool.execute.after", {
      tool: "shell",
      sessionID: "s1",
      input: { command: "git switch -c feat/8-plugin" },
      status: "completed",
      result: { output: "" },
    })
    expect(await binding()).toMatchObject({ issue: 8 })
    expect(fake.updates).toEqual([{ sessionID: "s1", title: "#8 Plugin work" }])
  })

  test("records the PR and posts the merge note", async () => {
    await bind({ issue: 8, source: "branch" })
    const view = "gh pr view 12 --json state,headRefOid"
    const fake = fakeContext(worktree, { s1: { id: "s1", title: "#8 Plugin work" } })
    await setup(fake.ctx, { run: git("feat/8-plugin", { [view]: ok('{"state":"MERGED","headRefOid":"a"}') }), env: {} })
    const after = (command: string, result: unknown) =>
      fake.fire("tool.execute.after", { tool: "shell", sessionID: "s1", input: { command }, status: "completed", result })
    await after("gh pr create --fill", { output: "https://github.com/o/r/pull/12" })
    expect(fake.updates.at(-1)).toEqual({ sessionID: "s1", title: "#8 Plugin work · PR #12" })
    await after("gh pr merge 12", { output: "" })
    expect(fake.synthetic.at(-1)?.text).toContain("follow-up")
  })

  test("ignores a failed call, another tool, a subagent's rename and its own failures", async () => {
    const fake = fakeContext(worktree, { child: { id: "child", parentID: "p" } })
    await setup(fake.ctx, { run: git("feat/8-plugin"), env: {} })
    const event = { tool: "shell", sessionID: "child", input: { command: "git switch -c feat/8-x" }, status: "completed" }
    await fake.fire("tool.execute.after", event)
    await fake.fire("tool.execute.after", { ...event, status: "error" })
    await fake.fire("tool.execute.after", { ...event, tool: "read" })
    expect(fake.updates).toEqual([])
    const broken = fakeContext(worktree, {})
    await setup(broken.ctx, { run: async () => Promise.reject(new Error("x")), env: {} })
    await broken.fire("tool.execute.after", { ...event, sessionID: "s1" })
  })
})

describe("the title and prompt hooks", () => {
  test("the title hook names a new session after its issue", async () => {
    const fake = fakeContext(worktree, { s1: { id: "s1" } })
    await setup(fake.ctx, { run: git("feat/8-add-thing"), env: {} })
    const event: { sessionID: string; result?: string } = { sessionID: "s1" }
    await fake.fire("session.title", event)
    expect(event.result).toBe("#8 add thing")
  })

  test("the title hook leaves an unbound session and a subagent to the model", async () => {
    const fake = fakeContext(worktree, { child: { id: "child", parentID: "p" } })
    await setup(fake.ctx, { run: git("main"), env: {} })
    const unbound: { sessionID: string; result?: string } = { sessionID: "s1" }
    await fake.fire("session.title", unbound)
    const child: { sessionID: string; result?: string } = { sessionID: "child" }
    await fake.fire("session.title", child)
    expect(unbound.result).toBeUndefined()
    expect(child.result).toBeUndefined()
  })

  test("the prompt hook renames a drifted title and posts a merge it notices", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "OPEN" })
    const view = "gh pr view 12 --json state,headRefOid"
    const fake = fakeContext(worktree, { s1: { id: "s1", title: "Something else" } })
    await setup(fake.ctx, { run: git("feat/8-plugin", { [view]: ok('{"state":"MERGED","headRefOid":"a"}') }), env: {} })
    await fake.fire("session.prompt", { sessionID: "s1" })
    expect(fake.updates).toEqual([{ sessionID: "s1", title: "#8 Something else · PR #12" }])
    expect(fake.synthetic.at(-1)?.text).toContain("merged")
  })

  test("the prompt hook does nothing for a subagent, outside git or when it fails", async () => {
    const fake = fakeContext(worktree, { child: { id: "child", parentID: "p" } })
    await setup(fake.ctx, { run: fakeRun({}), env: {} })
    await fake.fire("session.prompt", { sessionID: "child" })
    await fake.fire("session.prompt", { sessionID: "s1" })
    await fake.fire("session.title", { sessionID: "s1" })
    const broken = fakeContext(worktree, {})
    await setup(broken.ctx, { run: async () => Promise.reject(new Error("x")), env: {} })
    await broken.fire("session.prompt", { sessionID: "s1" })
    await broken.fire("session.title", { sessionID: "s1" })
    expect(fake.updates).toEqual([])
  })
})

describe("issue_session_archive", () => {
  const merged = (extra: Record<string, ProcessResult> = {}) =>
    git("feat/8-plugin", {
      "gh pr view 12 --json state,headRefOid": ok('{"state":"MERGED","headRefOid":"abc"}'),
      "git rev-parse HEAD": ok("abc\n"),
      "git status --porcelain": ok(""),
      "git rev-list --count HEAD --not --remotes": ok("0\n"),
      ...extra,
    })

  test("archives a merged, clean session", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "MERGED" })
    const fake = fakeContext(worktree, { s1: { id: "s1" } })
    await setup(fake.ctx, { run: merged(), env: {} })
    const result = await fake.tools[0]!.execute({}, { sessionID: "s1" })
    expect(result.content).toContain("archived")
    expect(fake.updates).toEqual([{ sessionID: "s1", archived: true }])
  })

  test("refuses with the reasons, fails closed, and needs a session", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "OPEN" })
    const fake = fakeContext(worktree, { s1: { id: "s1" } })
    await setup(fake.ctx, { run: merged({ "git status --porcelain": ok(" M x\n") }), env: {} })
    expect((await fake.tools[0]!.execute({}, { sessionID: "s1" })).content).toContain("uncommitted")
    expect((await fake.tools[0]!.execute({}, {})).content).toContain("no session")
    const broken = fakeContext(worktree, {})
    await setup(broken.ctx, { run: async () => Promise.reject(new Error("boom")), env: {} })
    expect((await broken.tools[0]!.execute({}, { sessionID: "s1" })).content).toContain("boom")
    expect(broken.updates).toEqual([])
  })

  test("lets an unbound session go and says so outside git", async () => {
    const fake = fakeContext(worktree, { s1: { id: "s1" } })
    await setup(fake.ctx, { run: git("main"), env: {} })
    expect((await fake.tools[0]!.execute({}, { sessionID: "s1" })).content).toContain("archived")
    const outside = fakeContext(worktree, {})
    await setup(outside.ctx, { run: fakeRun({}), env: {} })
    expect((await outside.tools[0]!.execute({}, { sessionID: "s1" })).content).toContain("not a git repository")
  })
})
