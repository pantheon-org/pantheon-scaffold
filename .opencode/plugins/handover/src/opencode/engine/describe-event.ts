import type { HandoverMeta, HandoverTrigger } from "../../core/types"

export const describeEvent = (
  iso: string,
  reason: HandoverMeta["reason"],
  trigger: HandoverTrigger | undefined,
  refreshed: boolean,
  messages: number,
): string => {
  const action = refreshed ? "refreshed" : "created"
  const why =
    reason === "quota" && trigger
      ? `${trigger.used_percent}% of the ${trigger.provider} ${trigger.window} window used`
      : reason === "command"
        ? "written on request (/handover)"
        : "written on request"
  return `${iso} ${action}: ${why}; ${messages} messages in the session`
}
