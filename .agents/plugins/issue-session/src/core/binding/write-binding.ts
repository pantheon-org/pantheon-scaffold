import { mkdir, rename, writeFile } from "node:fs/promises"
import { dirname } from "node:path"

import type { Binding } from "../types"

/** Writes the binding atomically: a temporary file beside it, then a rename over it. */
export const writeBinding = async (path: string, binding: Binding): Promise<void> => {
  await mkdir(dirname(path), { recursive: true })
  const temporary = `${path}.${process.pid}.tmp`
  await writeFile(temporary, `${JSON.stringify(binding, null, 2)}\n`)
  await rename(temporary, path)
}
