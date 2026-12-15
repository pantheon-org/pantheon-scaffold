import type { PluginContext } from "../types"

export const currentBranch = async (ctx: PluginContext): Promise<string | undefined> => {
  try {
    const info = await ctx.vcs.get({ directory: ctx.location.directory })
    return info?.data?.branch?.current ?? info?.branch?.current
  } catch {
    return undefined
  }
}
