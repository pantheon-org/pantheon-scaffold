import { readFile } from "node:fs/promises"

import type { Binding } from "../types"
import { asBinding } from "./as-binding"

/** The binding at `path`, or `undefined` when there is none or it cannot be read as one. */
export const readBinding = async (path: string): Promise<Binding | undefined> => {
  try {
    return asBinding(JSON.parse(await readFile(path, "utf8")))
  } catch {
    return undefined
  }
}
