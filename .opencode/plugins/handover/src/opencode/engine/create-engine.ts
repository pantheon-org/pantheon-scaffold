import type { HandoverOptions } from "../config"
import type { PluginContext } from "../types"
import type { Engine } from "./types"

export const createEngine = (
  ctx: PluginContext,
  options: HandoverOptions,
  directory: string,
  root: string,
): Engine => {
  return { ctx, options, directory, root, writtenAt: new Map() }
}
