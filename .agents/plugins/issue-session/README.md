# @pantheon/issue-session

Holds each Claude Code and OpenCode session in this repository to one GitHub issue. It binds the session to an issue, refuses a branch or a pull request for another issue, keeps the title `#<issue> <summary>` and then `· PR #<n>`, and lets the session archive only once its pull request has merged and nothing would be lost. [ADR-0067](../../../docs/adr/0067-hold-each-agent-session-to-one-issue-with-a-typescript-plugin.md) records why it exists and why it is TypeScript; #801 is its issue.

It is a guard on the commands an agent usually runs, not a seal. A command built at run time (a script, an alias, `eval`, a variable), the user's own terminal and GitHub's web UI do not pass through it.

## What it does

| Rule | Claude Code | OpenCode (experimental) |
|---|---|---|
| Bind the session to one issue | the checked-out issue branch at `SessionStart`, a branch command that left one checked out (`PostToolUse`), else a title starting `#N` | the same, from `execute.after` and the session title |
| Refuse drift | `PreToolUse` on `Bash`: exit 2, the reason shown to Claude | `execute.before` on the shell tool: throws |
| Keep the title | `sessionTitle` on `SessionStart` and `UserPromptSubmit`; mid-turn, the agent is told to call `set_session_title` | `session.update` at once, and the `title` hook |
| Find the PR | the URL `gh pr create` printed, else `gh pr list --head <branch>` once the branch is pushed | the same |
| Notice the merge | `gh pr merge`, or the PR's state read on each prompt while it is open | the same |
| Gate the archive | `PreToolUse` on `mcp__ccd_session_mgmt__archive_session` with `session_id: "self"` | the `issue_session_archive` tool |

A branch is an issue branch when it is `<type>/<N>-<slug>` with a type from `.github/commit-types.txt`, or the desktop app's own `claude/<N>-<slug>-<suffix>`. The commands it reads are `git switch -c|-C`, `git checkout -b|-B`, `git branch -m|-M`, `git worktree add -b|-B` and `gh pr create` (its `--head`, else the current branch), in every segment of a compound command (`&&`, `||`, `;`, `|`, `&`, newlines), after `env`, variable assignments and `git -C <dir>`. A branch with no issue number is allowed: the pre-push hook rejects it at push time. `gh issue create` is allowed, and a session with no binding is never refused.

The refusal names the two ways forward: start a new session for the other issue (`hand_off_to_session` or `start_session`), or, when it blocks this one and the user agrees, add its number to `blockers` in the binding.

### The archive gate

The gate fails closed: a read that fails is a reason to refuse. It lets the session go only when:

- the pull request is merged (a closed one is refused with "ask the user");
- `git status` lists nothing;
- `HEAD` is the merged pull request's head commit, or every commit is on a remote branch;
- `.context/` is empty, or its files were listed by an earlier refusal and have not changed since. Those files are deleted with the worktree, so the first refusal shows them, and archiving again with the same list goes through.

Whether a follow-up issue is left to file is the agent's judgement, not the gate's: the merge note and every refusal ask for it. The gate guards `"self"` only. A hook's session id is not the desktop app's `local_…` id, so an archive that names another session is left to the user.

## The binding

One JSON file per session, `<git common dir>/issue-sessions/<session id>.json`: shared by every worktree, outside the tree, never committed.

```json
{ "issue": 801, "source": "branch", "pr": 812, "prState": "OPEN", "blockers": [], "titleOptOut": false }
```

- Read it to see what a session is bound to; the `SessionStart` note prints its path.
- Delete it to unbind: the next prompt binds again from the checked-out branch.
- `blockers`: issues the user agreed block this one.
- `titleOptOut: true`: the user declined the rename, so the title is left alone.
- `contextListed`: the `.context/` files the gate last listed.

The gate leaves the file in place when it lets the session go: it runs before the archive, and an archive the app then refuses must pass the gate again (#902). So an archived session leaves its file behind, however it was archived. That is accepted: each file is a few hundred bytes under the git common directory, is read only by the session it is named after, and goes with the clone. Pruning by age or by pull request state could unbind a session that is still open. To clear them by hand, delete files in `issue-sessions/` while no session is running.

## Off switch and failure

- `ISSUE_SESSION_DISABLE=1` in the environment turns every hook off.
- Each hook runs `command -v bun >/dev/null 2>&1 || exit 0; exec bun …`, so a machine without Bun on the path sees nothing. To check: `command -v bun` in the shell Claude Code starts.
- Outside a git repository the hooks do nothing. Any other error lets the call through with one line on stderr, except in the archive gate, which refuses.

Measured on 23-12-2026 on this repository: a refused or allowed command takes 30 to 40 ms, the archive gate 120 ms, and a prompt that asks GitHub for the PR about 0.8 s. The PR is not looked up while the branch has no upstream.

## Wiring

- Claude Code: `presets/claude-hooks.pkl` adds the four hooks to the `.claude/settings.json` that the `claude-settings` Builtin renders. Change the preset and run `render`, never the file. A session reads its hooks when it starts, so a session that was running before the change does not have them.
- The Claude desktop app starts a session in a worktree with `--project-config-root` set to the main checkout, so it reads the main checkout's `.claude/settings.json`, not the worktree's. A change to the hooks reaches desktop sessions only once the main checkout has it. On 23-12-2026 a desktop session in a worktree ran none of the hooks from that worktree's settings, while a `claude -p` session started in the same folder ran them all.
- OpenCode discovers its adapter package under `.opencode/plugins/`. `!.agents/` and `!.opencode/` in `.gitignore` (from `presets/gitignore.pkl`) keep the plugin tracked where a global ignore file leaves those folders out.

## Layout

The plugin is split by harness: the shared code is here, each harness's code under its own folder, and each adapter imports the core by a relative path.

```text
.agents/plugins/issue-session/      shared: no harness API
  src/core/
    issue/        the issue of a branch or a title, the branch types
    command/      a shell command into branch and pull-request actions
    binding/      the per-session record: path, guard, read, write atomically
    decide/       bind, refuse, the wanted title, the archive verdict
    git/          the git reads, the process runner and its test double
    gh/           the gh reads, retried once without a stale GH_TOKEN
    session/      the steps both adapters run: facts, boundary, command, after-command, archive check
    types.ts      the shared shapes; constants.ts
.claude/hooks/issue-session/        Claude Code only: main.ts reads the hook's stdin; run.ts decides
.opencode/plugins/issue-session/    OpenCode only: the package OpenCode discovers; src/setup.ts registers it
```

Each function is its own module, its tests sit beside it, each directory has an `index.ts` barrel, and imports carry no file extension. Nothing has a runtime dependency, so the plugin works in every worktree with no install.

## Test

```bash
mise run test:issue-session
```

The task runs `bun test --coverage` in each of the three folders, and the `OpenCode plugin tests` workflow runs it on every pull request and push to `main`. The tests start no `git` or `gh`: a fake runner answers them. Each folder's `bunfig.toml` fails any of its files below 90% coverage; the adapters leave the core out, as its own tests measure it.

To try the Claude Code entry by hand, pipe it a hook payload:

```bash
printf '%s' '{"session_id":"probe","cwd":"'"$PWD"'","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"git switch -c feat/999-x"}}' \
  | bun .claude/hooks/issue-session/main.ts; echo "exit $?"
```

An unbound `probe` session exits 0. Bind it first with a `SessionStart` payload on an issue branch, and it exits 2 with the refusal. Then delete `<git common dir>/issue-sessions/probe.json`.

## Not automated

- A Claude Code hook cannot rename a session in the middle of a turn: the title follows at the next prompt, and until then the agent is asked to call `set_session_title`.
- No Claude Code hook can archive a session. The agent calls `archive_session`, and the gate decides.
- Whether a follow-up is left to file.
- Commands the parser does not read, which are allowed rather than refused.
- The OpenCode adapter is written against OpenCode's source (`anomalyco/opencode@5b0d2b4`) and tested against a fake context. It has not been run in OpenCode.

## Licence

MIT.
