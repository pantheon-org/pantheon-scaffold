import type { HandoverOptions } from "../config"

export const log = (options: HandoverOptions, ...args: unknown[]): void => {
  if (options.debug) console.error("[handover]", ...args)
}
