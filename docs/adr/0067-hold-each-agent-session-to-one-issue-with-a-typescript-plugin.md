# ADR-0067: Hold each agent session to one issue with a TypeScript plugin

- **Status:** Accepted
- **Date:** 2026-12-23
- **Provenance:** Decided by the owner on 23-12-2026, when asking for a plugin that enforces "one issue per session" in this repository only ("this project only for now - it might become something shared at a later date"), then accepting the reviewed plan and choosing no runtime dependency over Zod. Tracked in #801.

## Context

The owner works this repository with many agent sessions at once, in Claude Code and in OpenCode. Their rule is one issue per session: the session is bound to one issue, a new issue goes to a new session (a blocker excepted), the title reads `#<issue> <summary>` and then `· PR #<n>`, and the session archives itself after the merge once no follow-up is left to file and nothing would be lost. As advice, the rule drifted: on 23-12-2026 three live sessions had titles that did not match the branch they had checked out.

The two harnesses can enforce different parts of it. A Claude Code command hook can refuse a tool call and can set the session title, but only on `UserPromptSubmit` and `SessionStart`, and no hook can archive a session. An OpenCode plugin can refuse a tool call, rename a session and archive it, but it can only be TypeScript. ADR-0027 made the handover plugin the one TypeScript package in the repository.

## Decision

The issue-session plugin is self-contained TypeScript on Bun, outside the cargo workspace, with no runtime dependency and no build step, split by harness. The harness-neutral core (reading the issue from a branch, reading a shell command, the per-session binding, the decisions, the git and `gh` reads) is shared under `.agents/plugins/issue-session/`. The Claude Code adapter, a hook handler that `.claude/settings.json` runs on `SessionStart`, `UserPromptSubmit`, `PreToolUse` and `PostToolUse`, is under `.claude/hooks/issue-session/`. The OpenCode V2 plugin is under `.opencode/plugins/issue-session/`. No Claude Code code sits under `.opencode/`, and no OpenCode code under `.claude/`; each adapter imports the core by a relative path. The Claude Code hooks reach the rendered settings file through this repository's own preset, `presets/claude-hooks.pkl`.

It is a guard on the commands an agent usually runs, not a seal: a script, an alias, the user's own terminal or GitHub's web UI does not pass through it. The archive gate fails closed; every other hook fails open.

The Claude Code entry reads one JSON document on stdin and takes no argument, flag or `.env` value. It is a hook handler, not a command-line tool, so Rules 6, 12 and 13 of the TypeScript standards (cliffy, dotenvx, `-V`) do not apply to it. Rule 15 (Zod at a boundary) is not met: the package uses hand-written guards, and `no-luxon-zod-in-handover-plugin` in `docs/not-doing.yaml` now covers both plugins. Rule 9 (Luxon) is met because the package handles no dates.

## Alternatives considered

- **Rust for the Claude Code side.** A command hook can be any binary, but every new worktree would need `scaffold-release` built before its first hook fired, and the OpenCode side has to be TypeScript anyway, so the core would be written twice.
- **Shell for the Claude Code side.** The same duplication, and the command parsing is the part that most needs unit tests.
- **Zod as a runtime dependency.** It meets Rule 15, but `node_modules` would have to be installed in every worktree. Until then the Claude Code hooks would do nothing, and the OpenCode plugin would not load. Worktrees are created all the time here, so the plugin would be off in most of them. The owner chose no dependency.
- **A user-level hook or desktop mod** for every repository. The owner chose this repository only, for now.
- **The desktop app's "Auto-archive after PR merge or close" setting.** It archives on every merge and on a close, with no way to wait for a follow-up, so it was left off.

## Consequences

- The repository has two TypeScript packages, each with its own test task (`mise run test:handover`, `mise run test:issue-session`), both run by the `OpenCode plugin tests` workflow. The cargo workspace, `hk` and the Rust gates do not see them.
- Every Claude Code session in this repository runs the hooks. Without Bun on the path they are silent, and `ISSUE_SESSION_DISABLE=1` turns them off.
- A Claude Code session is renamed at the next prompt, not in the middle of a turn. Between the two, the plugin tells the agent to call `set_session_title`. Whether a follow-up is left to file stays the agent's judgement, prompted when the merge is noticed.
- The OpenCode adapter is built against OpenCode's source (`anomalyco/opencode@5b0d2b4`) and tested against a fake context. It has not been run in OpenCode, and it is marked experimental until it has.
- An accepted risk: a command shape the parser does not know is allowed rather than refused.

## Evidence

- [.agents/plugins/issue-session/README.md](../../.agents/plugins/issue-session/README.md): the package, its hooks, the binding file and what it does not catch.
- [presets/claude-hooks.pkl](../../presets/claude-hooks.pkl): the hooks added to the rendered settings.
- [ADR-0027](0027-write-the-handover-plugin-in-typescript-outside-the-rust-workspace.md): the first TypeScript package, which this one follows.
- [docs/not-doing.yaml](../not-doing.yaml): `no-luxon-zod-in-handover-plugin`, widened to both plugins.
- #801: the issue.
