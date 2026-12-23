import type { Action } from "../types"
import { readGh } from "./read-gh"
import { readGit } from "./read-git"
import { splitSegments } from "./split-segments"
import { tokenize } from "./tokenize"
import { unwrap } from "./unwrap"

/** Every branch and pull-request action in a shell command, segment by segment. */
export const readCommand = (command: string): Action[] =>
  splitSegments(command).flatMap((segment) => {
    const words = unwrap(tokenize(segment))
    const action = readGit(words) ?? readGh(words)
    return action ? [action] : []
  })
