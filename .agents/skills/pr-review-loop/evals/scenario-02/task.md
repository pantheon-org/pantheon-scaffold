# Scenario 2: A bot's finding is pinned to a commit the pull request has moved past

## User Prompt

PR-Agent's open comment on my pull request says my new helper `without_retired_labels_path` uses
`.expect("valid")` in crate code and should not. I removed that `expect` in my latest commit, but
the comment still shows the older commit, and I posted `/review` twice — the second time nothing
updated. Is there something else I need to fix, or is the comment right and I missed a place? And should I
resolve the thread once I have answered?
