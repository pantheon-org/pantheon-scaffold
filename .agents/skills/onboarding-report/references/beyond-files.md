# What the dry run does not show

- **Settings.** Rulesets and required checks (`gh api repos/<owner>/<repo>/rulesets`), the secrets and variables the workflows name (`grep -rhoE '(secrets|vars)\.[A-Z_]+' .github`), and installed Apps.
- **Who owns it.** A repository on a personal account does not receive the organisation's secrets or variables.
- **Releases.** How it releases today, what triggers it and the latest tag, against what the release Builtins render.
- **Required check names.** Rendered workflows rename jobs, so a ruleset that requires an old name would block every pull request.
- **Ecosystem and tools.** Languages, test runners and linters with no Builtin.
- **Its own workflows.** Each is kept, duplicated by a Builtin, or a candidate to port.
- **Renovate or Dependabot**, committed build output, submodules and large files.
