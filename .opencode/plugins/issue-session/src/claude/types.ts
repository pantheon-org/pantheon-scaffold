/**
 * The Claude Code hook contract this adapter reads and writes, written out structurally: one JSON
 * document on stdin, an exit code, and JSON or text on stdout and stderr.
 */
import type { Binding, Run } from "../core/types"

/** The fields of a hook's stdin that this adapter uses; anything else is ignored. */
export interface HookInput {
  readonly session_id: string
  readonly cwd: string
  readonly hook_event_name: string
  /** Present only when the hook fires inside a subagent. */
  readonly agent_id?: string
  /** On `SessionStart` and `UserPromptSubmit`. */
  readonly session_title?: string
  readonly tool_name?: string
  readonly tool_input?: unknown
  readonly tool_response?: unknown
}

/** What the hook process does: exit 2 blocks a `PreToolUse` call and shows `stderr` to Claude. */
export interface HookResult {
  readonly exitCode: number
  readonly stdout?: string
  readonly stderr?: string
}

/** The I/O the adapter needs, injected so tests start no process. */
export interface ClaudeDeps {
  readonly run: Run
  readonly env: Readonly<Record<string, string | undefined>>
}

/** What every handler reads about the session before it decides. */
export interface SessionFacts {
  readonly worktree: string
  readonly branch: string | undefined
  readonly types: readonly string[]
  readonly bindingFile: string
  readonly binding: Binding | undefined
}
