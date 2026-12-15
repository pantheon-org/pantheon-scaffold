import { mkdir } from "node:fs/promises"

export const ensureHandoverDir = async (directory: string): Promise<void> => {
  await mkdir(directory, { recursive: true })
}
