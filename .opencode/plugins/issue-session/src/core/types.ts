/**
 * The harness-neutral shapes: what a shell command does to branches and pull requests, the record
 * that binds a session to its issue, and a decision about a call.
 */

/** A branch a command creates, renames to, or creates for a new worktree. */
export interface BranchAction {
  readonly kind: "branch"
  readonly verb: "create" | "rename" | "worktree"
  readonly branch: string
  /** The directory a `git -C <dir>` ran it in, when one was given. */
  readonly dir?: string
}

/** `gh pr create`: the branch it opens the PR from, when `--head` names one. */
export interface PrCreateAction {
  readonly kind: "pr-create"
  readonly head?: string
}

/** `gh pr merge`, with the PR number when the command names one. */
export interface PrMergeAction {
  readonly kind: "pr-merge"
  readonly pr?: number
}

export type Action = BranchAction | PrCreateAction | PrMergeAction

/** The state GitHub reports for a pull request. */
export type PrState = "OPEN" | "MERGED" | "CLOSED"

/** The one issue a session is held to, kept in `<git common dir>/issue-sessions/<session id>.json`. */
export interface Binding {
  readonly issue: number
  readonly source: "branch" | "title"
  readonly pr?: number
  readonly prState?: PrState
  /** Issues the user agreed block this one, so a branch for them is not refused. */
  readonly blockers: readonly number[]
  /** Set when the user declined the rename: the title is left alone. */
  readonly titleOptOut: boolean
  /** The `.context/` files the archive gate last listed, so a second archive with the same list goes through. */
  readonly contextListed?: readonly string[]
}

/** Whether a call goes ahead, and why not when it does not. */
export type Verdict = { readonly allow: true } | { readonly allow: false; readonly reason: string }

/** What a finished process left: its exit code (-1 when it could not run or timed out) and its output. */
export interface ProcessResult {
  readonly code: number
  readonly stdout: string
}

/** How to run one program; injected so tests never start a process. */
export interface RunOptions {
  readonly cwd: string
  readonly env?: Readonly<Record<string, string | undefined>>
  readonly timeoutMs?: number
}

export type Run = (args: readonly string[], options: RunOptions) => Promise<ProcessResult>

/** The I/O a harness adapter hands the core: a process runner and the environment `gh` runs with. */
export interface SessionDeps {
  readonly run: Run
  readonly env: Readonly<Record<string, string | undefined>>
}

/** What every decision reads about a session first. */
export interface SessionFacts {
  readonly worktree: string
  readonly branch: string | undefined
  readonly types: readonly string[]
  readonly bindingFile: string
  readonly binding: Binding | undefined
}
