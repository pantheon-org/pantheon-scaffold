import { readdir } from "node:fs/promises"
import { join, relative } from "node:path"

/** Every file under `<worktree>/.context`, relative to the worktree and sorted; none when it is absent. */
export const contextFiles = async (worktree: string): Promise<string[]> => {
  try {
    const entries = await readdir(join(worktree, ".context"), { recursive: true, withFileTypes: true })
    return entries
      .filter((entry) => entry.isFile())
      .map((entry) => relative(worktree, join(entry.parentPath, entry.name)))
      .sort()
  } catch {
    return []
  }
}
