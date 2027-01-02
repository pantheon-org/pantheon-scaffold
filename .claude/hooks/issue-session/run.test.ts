import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { fakeRun } from "../../../.agents/plugins/issue-session/src/core/git/fake-run"
import type { ProcessResult } from "../../../.agents/plugins/issue-session/src/core/types"
import { run } from "./run"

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

const git = (branch: string, extra: Record<string, ProcessResult> = {}) => ({
  "git rev-parse --path-format=absolute --git-common-dir": ok(`${gitDir}\n`),
  "git branch --show-current": ok(`${branch}\n`),
  ...extra,
})
const bindingFile = () => join(gitDir, "issue-sessions", "s1.json")
const binding = async () => JSON.parse(await readFile(bindingFile(), "utf8"))
const bind = async (record: object) => {
  await mkdir(join(gitDir, "issue-sessions"), { recursive: true })
  await writeFile(bindingFile(), JSON.stringify({ blockers: [], titleOptOut: false, ...record }))
}
const input = (event: string, fields: object = {}) =>
  JSON.stringify({ session_id: "s1", cwd: worktree, transcript_path: "/t", hook_event_name: event, ...fields })
const output = (stdout: string | undefined) => JSON.parse(stdout ?? "{}").hookSpecificOutput

describe("run: guards", () => {
  test("does nothing when the plugin is turned off", async () => {
    expect(await run(input("SessionStart"), { run: fakeRun({}), env: { ISSUE_SESSION_DISABLE: "1" } })).toEqual({
      exitCode: 0,
    })
  })

  test("fails open on input it cannot read", async () => {
    const result = await run("not json", { run: fakeRun({}), env: {} })
    expect(result.exitCode).toBe(0)
    expect(result.stderr).toContain("issue-session")
  })

  test("does nothing outside a git repository or for an event it does not handle", async () => {
    expect(await run(input("SessionStart"), { run: fakeRun({}), env: {} })).toEqual({ exitCode: 0 })
    expect(await run(input("Stop"), { run: fakeRun(git("main")), env: {} })).toEqual({ exitCode: 0 })
  })
})

describe("run: SessionStart and UserPromptSubmit", () => {
  test("binds to the issue branch and sets the title", async () => {
    const result = await run(input("SessionStart", { source: "startup", session_title: "Plugin work" }), {
      run: fakeRun(git("feat/8-plugin")),
      env: {},
    })
    expect(result.exitCode).toBe(0)
    expect(output(result.stdout)).toMatchObject({ hookEventName: "SessionStart", sessionTitle: "#8 Plugin work" })
    expect(output(result.stdout).additionalContext).toContain("bound to #8")
    expect(await binding()).toMatchObject({ issue: 8, source: "branch" })
  })

  test("binds to a #N title when the branch names no issue", async () => {
    const result = await run(input("UserPromptSubmit", { prompt: "go", session_title: "#9 thing" }), {
      run: fakeRun(git("claude/angry-x")),
      env: {},
    })
    expect(result).toEqual({ exitCode: 0 })
    expect(await binding()).toMatchObject({ issue: 9, source: "title" })
  })

  test("leaves the title alone when the input carries none", async () => {
    const result = await run(input("UserPromptSubmit", { prompt: "go" }), { run: fakeRun(git("feat/8-plugin")), env: {} })
    expect(result.stdout).toBeUndefined()
  })

  test("never binds or renames in a subagent", async () => {
    const result = await run(input("UserPromptSubmit", { agent_id: "a", session_title: "x" }), {
      run: fakeRun(git("feat/8-plugin")),
      env: {},
    })
    expect(result).toEqual({ exitCode: 0 })
  })

  test("finds the PR of the issue branch and adds it to the title", async () => {
    await bind({ issue: 8, source: "branch" })
    const list = "gh pr list --head feat/8-plugin --state all --json number,state --limit 1"
    const result = await run(input("UserPromptSubmit", { prompt: "go", session_title: "#8 Plugin work" }), {
      run: fakeRun(
        git("feat/8-plugin", {
          [list]: ok('[{"number":12,"state":"OPEN"}]'),
          "git rev-parse --abbrev-ref --symbolic-full-name @{upstream}": ok("origin/feat/8-plugin\n"),
        }),
      ),
      env: {},
    })
    expect(output(result.stdout).sessionTitle).toBe("#8 Plugin work · PR #12")
    expect(await binding()).toMatchObject({ pr: 12, prState: "OPEN" })
  })

  test("does not ask GitHub for a PR while the branch has no upstream", async () => {
    await bind({ issue: 8, source: "branch" })
    const runner = fakeRun(git("feat/8-plugin"))
    await run(input("UserPromptSubmit", { prompt: "go", session_title: "#8 Plugin work" }), { run: runner, env: {} })
    expect(runner.calls.some((call) => call.args[0] === "gh")).toBe(false)
  })

  test("notices a merge on GitHub and reminds about follow-ups and the archive", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "OPEN" })
    const view = "gh pr view 12 --json state,headRefOid"
    const result = await run(input("UserPromptSubmit", { prompt: "go", session_title: "#8 Plugin work · PR #12" }), {
      run: fakeRun(git("feat/8-plugin", { [view]: ok('{"state":"MERGED","headRefOid":"abc"}') })),
      env: {},
    })
    expect(output(result.stdout).additionalContext).toContain("merged")
    expect(output(result.stdout).additionalContext).toContain("follow-up")
    expect(output(result.stdout).sessionTitle).toBeUndefined()
    expect(await binding()).toMatchObject({ prState: "MERGED" })
  })

  test("keeps the binding when another issue's branch is checked out", async () => {
    await bind({ issue: 8, source: "branch" })
    const result = await run(input("SessionStart", { session_title: "#8 Plugin work" }), {
      run: fakeRun(git("feat/9-other")),
      env: {},
    })
    expect(output(result.stdout).additionalContext).toContain("bound to #8")
    expect(await binding()).toMatchObject({ issue: 8 })
  })
})

describe("run: PreToolUse", () => {
  test("refuses a branch for another issue with exit 2 and the reason on stderr", async () => {
    await bind({ issue: 8, source: "branch" })
    const result = await run(
      input("PreToolUse", { tool_name: "Bash", tool_input: { command: "git fetch && git switch -c feat/9-other" } }),
      { run: fakeRun(git("feat/8-plugin")), env: {} },
    )
    expect(result.exitCode).toBe(2)
    expect(result.stderr).toContain("bound to #8")
  })

  test("reads the current branch of the directory git -C names", async () => {
    await bind({ issue: 8, source: "branch" })
    const answers = git("feat/8-plugin")
    const runner = fakeRun(answers)
    await run(input("PreToolUse", { tool_name: "Bash", tool_input: { command: "git -C /other switch -c feat/8-b" } }), {
      run: runner,
      env: {},
    })
    expect(runner.calls.some((call) => call.options.cwd === "/other")).toBe(true)
  })

  test("allows the bound issue, an unbound session and other tools", async () => {
    const command = { tool_name: "Bash", tool_input: { command: "git switch -c feat/9-other" } }
    expect(await run(input("PreToolUse", command), { run: fakeRun(git("main")), env: {} })).toEqual({ exitCode: 0 })
    await bind({ issue: 9, source: "branch" })
    expect(await run(input("PreToolUse", command), { run: fakeRun(git("main")), env: {} })).toEqual({ exitCode: 0 })
    expect(
      await run(input("PreToolUse", { tool_name: "Read", tool_input: { file_path: "/x" } }), {
        run: fakeRun(git("main")),
        env: {},
      }),
    ).toEqual({ exitCode: 0 })
    expect(
      await run(input("PreToolUse", { tool_name: "Bash", tool_input: {} }), { run: fakeRun(git("main")), env: {} }),
    ).toEqual({ exitCode: 0 })
  })
})

describe("run: the archive gate", () => {
  const archive = (session_id: string) =>
    input("PreToolUse", { tool_name: "mcp__ccd_session_mgmt__archive_session", tool_input: { session_id } })
  const merged = (extra: Record<string, ProcessResult> = {}) =>
    git("feat/8-plugin", {
      "gh pr view 12 --json state,headRefOid": ok('{"state":"MERGED","headRefOid":"abc"}'),
      "git rev-parse HEAD": ok("abc\n"),
      "git status --porcelain": ok(""),
      "git rev-list --count HEAD --not --remotes": ok("1\n"),
      ...extra,
    })

  test("lets a merged, clean session go twice, leaving its binding as it was", async () => {
    // The app can refuse an archive the gate allowed, and the next attempt must pass again (#902).
    await bind({ issue: 8, source: "branch", pr: 12, prState: "MERGED", blockers: [9], titleOptOut: true })
    const before = await readFile(bindingFile(), "utf8")
    for (const _attempt of [1, 2]) {
      expect(await run(archive("self"), { run: fakeRun(merged()), env: {} })).toEqual({ exitCode: 0 })
      expect(await readFile(bindingFile(), "utf8")).toBe(before)
    }
  })

  test("refuses with every reason, and lets the same .context list through the second time", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "MERGED" })
    await mkdir(join(worktree, ".context"))
    await writeFile(join(worktree, ".context", "note.md"), "")
    const first = await run(archive("self"), { run: fakeRun(merged()), env: {} })
    expect(first.exitCode).toBe(2)
    expect(first.stderr).toContain(".context/note.md")
    expect(await binding()).toMatchObject({ contextListed: [".context/note.md"] })
    expect(await run(archive("self"), { run: fakeRun(merged()), env: {} })).toEqual({ exitCode: 0 })
  })

  test("fails closed when gh cannot answer", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "OPEN" })
    const result = await run(archive("self"), {
      run: fakeRun(merged({ "gh pr view 12 --json state,headRefOid": { code: 1, stdout: "" } })),
      env: {},
    })
    expect(result.exitCode).toBe(2)
    expect(result.stderr).toContain("could not read")
  })

  test("fails closed when the gate itself breaks", async () => {
    await bind({ issue: 8, source: "branch", pr: 12 })
    const broken = Object.assign(async () => {
      throw new Error("boom")
    }, { calls: [] })
    const answers = git("feat/8-plugin")
    const runner = async (args: readonly string[], options: { cwd: string }) =>
      args[0] === "gh" ? broken() : fakeRun(answers)(args, options)
    const result = await run(archive("self"), { run: runner, env: {} })
    expect(result.exitCode).toBe(2)
    expect(result.stderr).toContain("boom")
  })

  test("leaves another session's archive to the user", async () => {
    await bind({ issue: 8, source: "branch" })
    expect(await run(archive("local_other"), { run: fakeRun(merged()), env: {} })).toEqual({ exitCode: 0 })
  })
})

describe("run: PostToolUse", () => {
  const post = (command: string, tool_response: unknown = { stdout: "" }) =>
    input("PostToolUse", { tool_name: "Bash", tool_input: { command }, tool_response })

  test("binds after an issue branch was created and asks for the title", async () => {
    const result = await run(post("git switch -c feat/8-plugin"), { run: fakeRun(git("feat/8-plugin")), env: {} })
    expect(await binding()).toMatchObject({ issue: 8 })
    expect(output(result.stdout).additionalContext).toContain("set_session_title")
  })

  test("does not bind when the branch command did not take", async () => {
    const result = await run(post("git switch -c feat/8-plugin"), { run: fakeRun(git("main")), env: {} })
    expect(result).toEqual({ exitCode: 0 })
  })

  test("records the PR a gh pr create printed", async () => {
    await bind({ issue: 8, source: "branch" })
    const result = await run(post("gh pr create --fill", { stdout: "https://github.com/o/r/pull/12\n" }), {
      run: fakeRun(git("feat/8-plugin")),
      env: {},
    })
    expect(await binding()).toMatchObject({ pr: 12, prState: "OPEN" })
    expect(output(result.stdout).additionalContext).toContain("· PR #12")
  })

  test("reminds about follow-ups once gh pr merge has merged", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "OPEN" })
    const result = await run(post("gh pr merge 12 --squash"), {
      run: fakeRun(git("feat/8-plugin", { "gh pr view 12 --json state,headRefOid": ok('{"state":"MERGED","headRefOid":"a"}') })),
      env: {},
    })
    expect(output(result.stdout).additionalContext).toContain("follow-up")
    expect(await binding()).toMatchObject({ prState: "MERGED" })
  })

  test("says nothing for an auto-merge that has not landed, or a command with no action", async () => {
    await bind({ issue: 8, source: "branch", pr: 12, prState: "OPEN" })
    const runner = fakeRun(git("feat/8-plugin", { "gh pr view 12 --json state,headRefOid": ok('{"state":"OPEN","headRefOid":"a"}') }))
    expect(await run(post("gh pr merge --auto"), { run: runner, env: {} })).toEqual({ exitCode: 0 })
    expect(await run(post("ls"), { run: runner, env: {} })).toEqual({ exitCode: 0 })
  })
})

describe("run: errors", () => {
  test("lets a call through when a handler throws something that is not an Error", async () => {
    const throwing = async () => {
      throw "plain"
    }
    const result = await run(input("PreToolUse", { tool_name: "Bash", tool_input: { command: "ls" } }), {
      run: throwing,
      env: {},
    })
    expect(result).toEqual({ exitCode: 0, stderr: "issue-session: plain; letting the call through" })
  })
})
