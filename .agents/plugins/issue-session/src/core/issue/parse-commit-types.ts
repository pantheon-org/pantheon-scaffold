/** The types in `.github/commit-types.txt`: one per line, comments and blank lines ignored. */
export const parseCommitTypes = (text: string): string[] =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("#"))
