# @pantheon/handover

An OpenCode plugin that writes a handover note for every session still running when the OpenCode Go allowance nears its limit, so a session that is cut off leaves its work where the next one can find it. The `session-handover` skill reads those notes in any harness and closes them when the work lands.

## What it does

- Every minute it reads the OpenCode Go windows from the [`opencode-quota`](https://github.com/slkiser/opencode-quota) plugin — over that plugin's RPC, or from its snapshot file at `${XDG_STATE_HOME:-~/.local/state}/opencode/opencode-quota/snapshot-v6.json` when the RPC is not answering. A reading older than `maxSnapshotAgeMs` is ignored.
- When a window is at or past `thresholdPercent` used (90% by default) and a session is still running (`time.busy` newer than `time.idle`, not archived), it writes `.context/handovers/<stamp>-<slug>.md` with `status: open`: the mission, the last exchange, the pending todos, the files a tool changed and the commands that ran. No model call is made, because the allowance is exactly what the note exists to preserve.
- It refreshes the same note every `refreshMinutes` while the session stays above the threshold, and never writes a second note for one session.
- A subagent session is skipped: its work is in the parent's transcript.

Without the quota plugin, the automatic trigger stays off: the plugin logs one warning and `/handover` and the tools below still work.

## Install

The trigger reads the OpenCode Go windows from `@slkiser/opencode-quota`, so the two plugins are declared together and the quota plugin comes first:

```jsonc
{
  "plugins": [
    "@slkiser/opencode-quota",
    { "package": "./.opencode/plugins/handover", "options": { "thresholdPercent": 90 } }
  ]
}
```

A config that lists only the handover plugin loads, writes notes on demand and never fires the automatic trigger. For another project, use an absolute path for the handover package in `~/.config/opencode/opencode.jsonc`. OpenCode discovers plugin package directories under `.opencode/plugins/` on its own, but it loads them before configured plugins; because the quota plugin must load first, the handover package is still listed after it here. OpenCode keeps one instance of a package that is both discovered and listed.

## Options

| Option | Default | Means |
|---|---|---|
| `enabled` | `true` | Turn the automatic trigger off and keep the tools. |
| `directory` | `.context/handovers` | Where notes go, relative to the project root or absolute. |
| `provider` | `opencode-go` | The quota provider to read. |
| `windows` | `["five_hour", "week", "month"]` | Which windows can trigger a note. Empty means every window. |
| `thresholdPercent` | `90` | Used percent at which a note is taken. |
| `pollMs` | `60000` | How often the quota is read. |
| `refreshMinutes` | `10` | Above the threshold, how long before a session's note is refreshed. |
| `maxSnapshotAgeMs` | `900000` | A quota reading older than this is ignored. |
| `quotaRpcTimeoutMs` | `1500` | How long the quota RPC may take before the snapshot file is used. |
| `includeChildSessions` | `false` | Hand over subagent sessions too. |
| `busyMaxAgeMs` | `21600000` | A session busy longer than this is a leftover, not in flight. |
| `redact` | `true` | Redact credentials quoted from the transcript. |
| `maxFieldChars` | `6000` | Cap on each quoted text field. |
| `debug` | `false` | Log the decisions to stderr. |

## Tools and command

| Name | Does |
|---|---|
| `handover_write` | Write or refresh this session's note now, whatever the quota says. |
| `handover_list` | List the notes, open by default. |
| `handover_complete` | Flip an open note to `completed` with a summary and evidence. |
| `/handover` | Write a note for this session on demand. |

## Layout

```text
src/core/                the document, the store and the redaction: no OpenCode API, no harness
  types.ts               the handover document and note types
  document/              front matter, sections, timeline, render and parse
  store/                 find, list, write atomically, close
  redact/                credentials out of a quoted transcript
  index.ts               barrel
src/opencode/            the adapter that can be replaced
  index.ts               the plugin entry (barrel)
  plugin/                setup, timer, logging and display path
  engine/                the rule: is a window spent, and which sessions are owed a note
  quota/                 the quota plugin's RPC and snapshot file
  collect/               a live session into the facts a note records
  config/                options and defaults
  tools/                 write, list and complete tool definitions
  types.ts               the OpenCode API this plugin uses
```

Each function is its own module, its tests sit beside it (`foo.ts` → `foo.test.ts`), and each
directory has an `index.ts` barrel; imports carry no file extension. `bun test --coverage` finds
the tests and fails below the 90% threshold of `bunfig.toml`; `files` excludes `*.test.ts`, so a
published package would not ship them.

`src/core/` is the part worth sharing across harnesses. It takes a directory, a session header and a set of facts, and writes files a person or another agent can read with `grep` and edit by hand. A bundler for another harness replaces `src/opencode/` and keeps the rest.

## Test

```bash
bun test --coverage
```

From the repository root, `mise run test:handover` runs the same command with the plugin directory
as its working directory, so Bun reads `bunfig.toml`; the `OpenCode plugin tests` workflow runs the same
task on every pull request and push to `main`. The tests drive the engine with a fake OpenCode
server: no network, no quota plugin, no running OpenCode.

## Boundaries

- The quota figures belong to `opencode-quota`; this plugin only reads them. If that plugin changes
  its RPC or its snapshot shape, this one reads nothing, warns once and leaves the automatic trigger
  off rather than guessing.
- The note is an index, not a backup. It points at the session transcript, and a session deleted
  from the harness's history leaves only the note.
- The repository's code is Rust ([AGENTS.md](../../../AGENTS.md)), and an OpenCode plugin can only
  be TypeScript. This package is the recorded exception
  ([ADR-0027](../../../docs/adr/0027-write-the-handover-plugin-in-typescript-outside-the-rust-workspace.md)):
  it is a local plugin, it has no runtime dependency, and it is expected to move to its own
  repository with the dev-kit that bundles plugins for several harnesses.

## Licence

MIT.
