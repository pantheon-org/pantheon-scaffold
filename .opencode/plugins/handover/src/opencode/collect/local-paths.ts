import { isAbsolute, relative } from "node:path"

/** Paths inside the session directory, so the note reads like the diff a person would see. */
export const localPaths = (files: string[] | undefined, directory: string): string[] | undefined => {
  if (!files) return files
  return files.map((file) => {
    if (!isAbsolute(file)) return file
    const relativePath = relative(directory, file)
    return relativePath && !relativePath.startsWith("..") ? relativePath : file
  })
}
