import type { SessionInfoLike } from "../types"

export const isBusy = (session: SessionInfoLike, now: number, maxAgeMs: number): boolean => {
  const busy = session.time?.busy
  if (typeof busy !== "number" || !Number.isFinite(busy)) return false
  if (session.time?.archived) return false
  const idle = session.time?.idle
  if (typeof idle === "number" && busy <= idle) return false
  return now - busy <= maxAgeMs
}
