import { relative } from "node:path"

export const displayPath = (root: string, path: string): string => {
  const relativePath = relative(root, path)
  return relativePath.startsWith("..") ? path : relativePath
}
