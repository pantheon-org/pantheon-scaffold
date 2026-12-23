import { describe, expect, test } from "bun:test"

import type { Binding } from "../types"
import { archiveVerdict, type ArchiveFacts } from "./archive-verdict"
import { bindFrom } from "./bind-from"
import { checkAction } from "./check-action"
import { slugOf } from "./slug-of"
import { summaryOf } from "./summary-of"
import { wantedTitle } from "./wanted-title"

const types = ["feat", "fix"]
const bound: Binding = { issue: 8, source: "branch", blockers: [3], titleOptOut: false }

describe("bindFrom", () => {
  test("binds to the branch first, then to the title", () => {
    expect(bindFrom("feat/8-x", "#9 other", types)).toEqual({ issue: 8, source: "branch", blockers: [], titleOptOut: false })
    expect(bindFrom("main", "#9 other", types)).toEqual({ issue: 9, source: "title", blockers: [], titleOptOut: false })
    expect(bindFrom(undefined, undefined, types)).toBeUndefined()
  })
})

describe("checkAction", () => {
  const facts = { binding: bound, types, currentBranch: "feat/8-x", bindingFile: "/g/issue-sessions/s.json" }

  test("allows a branch for the bound issue, for a blocker or with no issue number", () => {
    expect(checkAction({ kind: "branch", verb: "create", branch: "feat/8-y" }, facts)).toEqual({ allow: true })
    expect(checkAction({ kind: "branch", verb: "create", branch: "fix/3-y" }, facts)).toEqual({ allow: true })
    expect(checkAction({ kind: "branch", verb: "rename", branch: "scratch" }, facts)).toEqual({ allow: true })
  })

  test("refuses a branch for another issue, naming the way out", () => {
    const verdict = checkAction({ kind: "branch", verb: "worktree", branch: "feat/9-y" }, facts)
    expect(verdict.allow).toBe(false)
    const reason = verdict.allow ? "" : verdict.reason
    expect(reason).toContain("bound to #8")
    expect(reason).toContain("#9")
    expect(reason).toContain("hand_off_to_session")
    expect(reason).toContain("/g/issue-sessions/s.json")
  })

  test("reads gh pr create against --head, else the current branch", () => {
    expect(checkAction({ kind: "pr-create", head: "feat/9-y" }, facts).allow).toBe(false)
    expect(checkAction({ kind: "pr-create" }, facts)).toEqual({ allow: true })
    expect(checkAction({ kind: "pr-create" }, { ...facts, currentBranch: "feat/9-y" }).allow).toBe(false)
    expect(checkAction({ kind: "pr-create" }, { ...facts, currentBranch: undefined })).toEqual({ allow: true })
  })

  test("never refuses a merge or an unbound session", () => {
    expect(checkAction({ kind: "pr-merge", pr: 1 }, facts)).toEqual({ allow: true })
    expect(checkAction({ kind: "branch", verb: "create", branch: "feat/9-y" }, { ...facts, binding: undefined })).toEqual({
      allow: true,
    })
  })
})

describe("summaryOf and slugOf", () => {
  test("summaryOf drops a leading issue and a trailing PR", () => {
    expect(summaryOf("#801 issue-session plugin · PR #802")).toBe("issue-session plugin")
    expect(summaryOf("#620: move the config")).toBe("move the config")
    expect(summaryOf("Plain title")).toBe("Plain title")
    expect(summaryOf(undefined)).toBe("")
  })

  test("slugOf turns a branch into words", () => {
    expect(slugOf("feat/801-issue-session-plugin")).toBe("issue session plugin")
    expect(slugOf("claude/757-native-status-gate-1af833")).toBe("native status gate")
    expect(slugOf("main")).toBe("")
    expect(slugOf(undefined)).toBe("")
  })
})

describe("wantedTitle", () => {
  test("puts the issue first and the PR last", () => {
    expect(wantedTitle(bound, "Plugin work", "feat/8-x")).toBe("#8 Plugin work")
    expect(wantedTitle({ ...bound, pr: 12 }, "#8 Plugin work", "feat/8-x")).toBe("#8 Plugin work · PR #12")
    expect(wantedTitle(bound, "#5 wrong issue", "feat/8-x")).toBe("#8 wrong issue")
  })

  test("falls back to the branch slug, then to a placeholder", () => {
    expect(wantedTitle(bound, "", "feat/8-add-thing")).toBe("#8 add thing")
    expect(wantedTitle(bound, undefined, undefined)).toBe("#8 issue work")
  })

  test("wants nothing when the title is right or the user opted out", () => {
    expect(wantedTitle(bound, "#8 Plugin work", "feat/8-x")).toBeUndefined()
    expect(wantedTitle({ ...bound, titleOptOut: true }, "Mine", "feat/8-x")).toBeUndefined()
  })
})

describe("archiveVerdict", () => {
  const clean: ArchiveFacts = {
    binding: { ...bound, pr: 12 },
    pr: { state: "MERGED", headOid: "abc" },
    head: "abc",
    dirty: false,
    notOnRemotes: 0,
    contextFiles: [],
  }
  const reason = (facts: ArchiveFacts) => {
    const { verdict } = archiveVerdict(facts)
    return verdict.allow ? "" : verdict.reason
  }

  test("allows a merged PR with nothing left behind", () => {
    expect(archiveVerdict(clean)).toEqual({ verdict: { allow: true } })
  })

  test("allows an unbound session: the rule does not apply to it", () => {
    expect(archiveVerdict({ ...clean, binding: undefined, pr: undefined })).toEqual({ verdict: { allow: true } })
  })

  test("refuses until the PR is merged, and asks the user about a closed one", () => {
    expect(reason({ ...clean, binding: bound, pr: undefined })).toContain("no pull request")
    expect(reason({ ...clean, pr: undefined })).toContain("could not read")
    expect(reason({ ...clean, pr: { state: "OPEN", headOid: "abc" } })).toContain("not merged")
    expect(reason({ ...clean, pr: { state: "CLOSED", headOid: "abc" } })).toContain("ask the user")
  })

  test("refuses uncommitted work, or a git failure", () => {
    expect(reason({ ...clean, dirty: true })).toContain("uncommitted")
    expect(reason({ ...clean, dirty: undefined })).toContain("git status")
  })

  test("counts work as pushed when HEAD is the merged head or is on a remote", () => {
    expect(archiveVerdict({ ...clean, notOnRemotes: 4 }).verdict).toEqual({ allow: true })
    expect(archiveVerdict({ ...clean, head: "def", notOnRemotes: 0 }).verdict).toEqual({ allow: true })
    expect(reason({ ...clean, head: "def", notOnRemotes: 2 })).toContain("2 commits")
    expect(reason({ ...clean, head: "def", notOnRemotes: undefined })).toContain("could not tell")
    expect(reason({ ...clean, head: undefined, notOnRemotes: 1 })).toContain("1 commit ")
  })

  test("lists .context files once, then lets the same list through", () => {
    const first = archiveVerdict({ ...clean, contextFiles: [".context/a.md"] })
    expect(first.verdict.allow).toBe(false)
    expect(first.contextListed).toEqual([".context/a.md"])
    expect(first.verdict.allow ? "" : first.verdict.reason).toContain(".context/a.md")
    const binding = { ...clean.binding!, contextListed: [".context/a.md"] }
    expect(archiveVerdict({ ...clean, binding, contextFiles: [".context/a.md"] }).verdict).toEqual({ allow: true })
    expect(archiveVerdict({ ...clean, binding, contextFiles: [".context/a.md", ".context/b.md"] }).verdict.allow).toBe(false)
  })

  test("names every reason at once and reminds about follow-ups", () => {
    const text = reason({ ...clean, pr: { state: "OPEN", headOid: "abc" }, dirty: true })
    expect(text).toContain("not merged")
    expect(text).toContain("uncommitted")
    expect(text).toContain("follow-up")
  })
})
