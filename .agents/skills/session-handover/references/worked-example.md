# A worked close

One note, picked up and closed. Abridged to the parts that change; everything not shown stays as it was.

## Before: an open note left by a session that ran out of allowance

```markdown
---
handover: 1
id: ho-20261214T025300Z-a1b2c3
status: open
created: 2026-12-14T02:53:00.000Z
updated: 2026-12-14T02:53:00.000Z
reason: quota
session:
  id: ses_abc123
  title: Fix the doctor verdict
  directory: /work/pantheon-scaffold
  branch: fix/303-doctor-verdict
---

# Fix the doctor verdict

## Next steps

- [x] Add the unknown verdict to the parser
- [ ] Print the unknown verdict in the doctor command
- [ ] Cover the new verdict with a feature

## Timeline

- 2026-12-14T02:53:00.000Z created: 92% of the provider five_hour window used; 42 messages in the session
```

## Pick it up: claim it, then check the tree

The next session appends a line and leaves the status alone:

```markdown
## Timeline

- 2026-12-14T02:53:00.000Z created: 92% of the provider five_hour window used; 42 messages in the session
- 2026-12-14T08:05:00.000Z claimed by agent:build in ses_def456
```

`git status` shows the parser change is uncommitted and matches the first, ticked step. The second and third steps are untouched, so both stay in the note.

## Do the work and verify it

Two steps are finished:

```bash
cargo test -p scaffold-core --lib doctor
cargo test -p scaffold-core --test doctor_verdict
```

The second command is the feature, and it passes. The work is committed and pushed on the branch the note named.

## Close it: four conditions, one edit

Every box is ticked, the verification passes, the branch is pushed, and the block is filled in the same edit:

```markdown
---
status: completed
updated: 2026-12-14T16:40:00.000Z
completed:
  at: 2026-12-14T16:40:00.000Z
  by: agent:build
  summary: Printed the unknown verdict and covered it with a feature.
  evidence:
    - cargo test -p scaffold-core --lib doctor
    - cargo test -p scaffold-core --test doctor_verdict
    - PR #331
---

## Next steps

- [x] Add the unknown verdict to the parser
- [x] Print the unknown verdict in the doctor command
- [x] Cover the new verdict with a feature

## Timeline

- 2026-12-14T02:53:00.000Z created: 92% of the provider five_hour window used; 42 messages in the session
- 2026-12-14T08:05:00.000Z claimed by agent:build in ses_def456
- 2026-12-14T16:40:00.000Z closed by agent:build: printed the unknown verdict and covered it

## Completion

Closed 2026-12-14T16:40:00.000Z by agent:build: Printed the unknown verdict and covered it with a feature.

- cargo test -p scaffold-core --lib doctor
- cargo test -p scaffold-core --test doctor_verdict
- PR #331
```

## A close that had to be refused

The same note, one step later, with the feature still failing on the malformed-input case. The session did **not** flip the status:

```markdown
---
status: open
---

## Timeline

- 2026-12-14T02:53:00.000Z created: 92% of the provider five_hour window used; 42 messages in the session
- 2026-12-14T08:05:00.000Z claimed by agent:build in ses_def456
- 2026-12-14T16:40:00.000Z two of three steps done; `cargo test -p scaffold-core --test doctor_verdict` fails on malformed input, so the note stays open
```

The failing command and the reason are in the timeline, so the next session starts at the failure rather than at the first box.
