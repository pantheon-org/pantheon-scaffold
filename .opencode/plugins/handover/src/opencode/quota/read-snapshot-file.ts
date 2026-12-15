import { readFile } from "node:fs/promises"

import type { HandoverOptions } from "../config"
import { normaliseSnapshot } from "./normalise-snapshot"
import { quotaSnapshotPath } from "./quota-snapshot-path"
import type { QuotaReading } from "./types"

export const readSnapshotFile = async (
  options: HandoverOptions,
  now: number,
): Promise<QuotaReading | undefined> => {
  try {
    const payload = JSON.parse(await readFile(quotaSnapshotPath(), "utf8")) as unknown
    return normaliseSnapshot(payload, options, now, "file")
  } catch {
    return undefined
  }
}
