# Git hooks

Pre-commit runs through `hk` (`hk.pkl`): `actionlint` on workflows, `pkl eval` on every package module, and `shfmt` on the hand-written scripts under `.github/scripts/`. The package's own scripts are byte-for-byte `pantheon-adr`'s, so they are not formatted. Hooks are installed with `hk install`. Let every hook run, and bypass one only when explicitly requested.
