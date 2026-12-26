# Shared agent artifacts

Every rule, skill and agent definition for this repository is stored once under `.agents/`:

- `.agents/rules/`: domain rules, one file each, common to every agent and too small to be a skill.
- `.agents/skills/`: one folder per skill, each with a `SKILL.md`.
- `.agents/agents/`: one Markdown file per agent definition.

Tool-specific paths only point at these:

- `AGENTS.md` at the root is the common instruction file. It links to these rules; it is not a copy of them.
- `CLAUDE.md` imports `AGENTS.md`; `.claude/rules` is a symlink to `.agents/rules`, so Claude loads every rule natively.
- `.opencode/opencode.jsonc` loads `AGENTS.md` through discovery and `.agents/rules/*.md` through `instructions`, and `.agents/skills` through `skills`.
- `.claude/rules`, `.claude/skills` and `.claude/agents` are symlinks to `.agents/rules`, `.agents/skills` and `.agents/agents`.
- `.opencode/agents` is a symlink to `.agents/agents`.

Do not create a second copy of a rule, skill or agent in a tool-specific folder. Add it under `.agents/` and link it, so every agent reads the same version. When a tool cannot load `.agents/` directly, add a symlink or a pointer to it.
