import { wantedTitle } from "../core/decide/wanted-title"
import type { Binding } from "../core/types"
import type { PluginContext } from "./types"

/** Renames the session at once when its title is not the one its binding wants. */
export const retitle = async (
  ctx: PluginContext,
  sessionID: string,
  binding: Binding,
  current: string | undefined,
  branch: string | undefined,
): Promise<void> => {
  const title = wantedTitle(binding, current ?? "", branch)
  if (title !== undefined) await ctx.session.update({ sessionID, title })
}
