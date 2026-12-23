import { rm } from "node:fs/promises"

/** Deletes the binding, which unbinds the session; a missing file is not an error. */
export const removeBinding = async (path: string): Promise<void> => {
  await rm(path, { force: true })
}
