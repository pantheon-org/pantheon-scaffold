import { readFile } from "node:fs/promises"
import { join } from "node:path"

import { DEFAULT_COMMIT_TYPES } from "../constants"
import { parseCommitTypes } from "./parse-commit-types"

/** The branch types the repository allows, from `.github/commit-types.txt`, else the defaults. */
export const readCommitTypes = async (worktree: string): Promise<string[]> => {
  try {
    const types = parseCommitTypes(await readFile(join(worktree, ".github", "commit-types.txt"), "utf8"))
    return types.length > 0 ? types : [...DEFAULT_COMMIT_TYPES]
  } catch {
    return [...DEFAULT_COMMIT_TYPES]
  }
}
