# Shared agent artifacts

Every shared rule, skill and agent definition is here, in one copy. The common `AGENTS.md` at the repository root is the entry point and links to the rules.

| Path | What it holds |
|---|---|
| `rules/` | one file per domain rule, common to every agent and too small to be a skill |
| `skills/` | one folder per skill, each with a `SKILL.md` |
| `agents/` | one Markdown file per agent definition |

## How each tool reaches them

- **OpenCode**: auto-loads the root `AGENTS.md`, and `.opencode/opencode.jsonc` loads `.agents/rules/*.md` through `instructions` and `skills/` through `skills`. `.opencode/agents` is a symlink to `agents/`.
- **Claude Code**: `CLAUDE.md` imports `AGENTS.md`, and `.claude/rules` is a symlink to `rules/`, so Claude loads every rule natively. `.claude/skills` and `.claude/agents` are symlinks to `skills/` and `agents/`.
- **Any other agent**: read the root `AGENTS.md`; its Rules section links every file in `rules/`.

Do not copy a rule, skill or agent into a tool-specific directory. Add it here and link it, so every agent reads the same version.

## Tool documentation

- OpenCode: <https://opencode.ai/docs>
- Claude Code: <https://code.claude.com/docs/en/overview>
