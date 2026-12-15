import { rename, unlink, writeFile } from "node:fs/promises"

export const writeAtomic = async (path: string, text: string): Promise<void> => {
  const temporary = `${path}.tmp-${process.pid}-${Math.random().toString(16).slice(2, 8)}`
  await writeFile(temporary, text, "utf8")
  try {
    await rename(temporary, path)
  } catch (error) {
    try {
      await unlink(temporary)
    } catch {
      // The temporary is already gone or cannot be removed; the original error matters more.
    }
    throw error
  }
}
