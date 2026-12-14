/**
 * Read the OpenCode Go windows from the `opencode-quota` plugin.
 *
 * The quota plugin keeps the last known figures in a snapshot file and serves the same figures
 * over its RPC. The RPC is preferred because it is the contract the plugin publishes and it holds
 * the live server state; the file is the fallback for a session where the quota plugin is loaded
 * but not answering. Neither is required: with no quota plugin the automatic trigger stays quiet
 * and the handover is still available on demand.
 */

import { homedir } from "node:os"
import { join } from "node:path"
import { readFile } from "node:fs/promises"

import type { HandoverTrigger } from "../core/document.js"
import type { HandoverOptions } from "./config.js"
import type { PluginContext } from "./types.js"

/**
 * The published RPC of `@slkiser/opencode-quota`. Only `snapshot` is called: it reads the last
 * known quota without spending a provider request, which matters precisely when the allowance is
 * nearly gone. The schema is deliberately loose: the callee validates the real shape.
 */
const QUOTA_RPC = {
  id: "slkiser.opencode-quota",
  methods: {
    snapshot: {
      input: { type: "object", additionalProperties: false },
      output: { type: "object" },
    },
  },
  events: {},
}

export interface QuotaReading {
  windows: HandoverTrigger[]
  checkedAt: number
  source: "rpc" | "file"
  stale: boolean
}

interface SnapshotRow {
  row?: SnapshotRow
  providerId?: string
  label?: string
  type?: string
  window?: string
  percentRemaining?: number
  resetsAt?: string
}

/**
 * The windows in a reading, least room first. Only rows that report a percentage count: dates,
 * unlimited plans and balances say nothing about how close the allowance is to its limit.
 */
export function triggerWindows(reading: QuotaReading | undefined, options: HandoverOptions): HandoverTrigger[] {
  if (!reading) return []
  const allowed = options.windows.map((window) => window.toLowerCase())
  return reading.windows
    .filter((window) => !allowed.length || allowed.includes(window.window.toLowerCase()))
    .sort((left, right) => right.used_percent - left.used_percent)
}

export async function readQuota(
  ctx: PluginContext,
  options: HandoverOptions,
  now: number,
): Promise<QuotaReading | undefined> {
  const fromRpc = await readRpc(ctx, options, now)
  if (fromRpc) return fromRpc
  return readSnapshotFile(options, now)
}

async function readRpc(ctx: PluginContext, options: HandoverOptions, now: number): Promise<QuotaReading | undefined> {
  try {
    const client = ctx.rpc(QUOTA_RPC) as { snapshot(input: unknown): Promise<unknown> }
    const answer = await withTimeout(client.snapshot({}), options.quotaRpcTimeoutMs)
    return normaliseSnapshot(answer, options, now, "rpc")
  } catch {
    return undefined
  }
}

async function readSnapshotFile(options: HandoverOptions, now: number): Promise<QuotaReading | undefined> {
  try {
    const payload = JSON.parse(await readFile(quotaSnapshotPath(), "utf8")) as unknown
    return normaliseSnapshot(payload, options, now, "file")
  } catch {
    return undefined
  }
}

/** `${XDG_STATE_HOME:-~/.local/state}/opencode/opencode-quota/snapshot-v6.json`. */
export function quotaSnapshotPath(): string {
  const state = process.env.XDG_STATE_HOME?.trim() || join(homedir(), ".local", "state")
  return join(state, "opencode", "opencode-quota", "snapshot-v6.json")
}

export function normaliseSnapshot(
  payload: unknown,
  options: HandoverOptions,
  now: number,
  source: QuotaReading["source"],
): QuotaReading | undefined {
  if (!isRecord(payload)) return undefined
  const snapshot = isRecord(payload.snapshot) ? payload.snapshot : payload
  const provider = findProvider(snapshot, options.provider)
  if (!provider) return undefined

  const checkedAt = number(provider.okAtMs) ?? number(provider.checkedAtMs) ?? 0
  const windows: HandoverTrigger[] = []
  for (const raw of provider.rows) {
    const row = raw.row ?? raw
    if (row.type && row.type !== "quota") continue
    const remaining = number(row.percentRemaining)
    if (remaining === undefined) continue
    if (!row.window && !row.label) continue
    windows.push({
      provider: options.provider,
      window: row.window ?? row.label ?? "quota",
      used_percent: round(100 - remaining),
      remaining_percent: round(remaining),
      resets_at: typeof row.resetsAt === "string" ? row.resetsAt : undefined,
    })
  }
  if (!windows.length) return undefined
  return {
    windows,
    checkedAt,
    source,
    stale: !checkedAt || now - checkedAt > options.maxSnapshotAgeMs,
  }
}

interface ProviderRows {
  rows: SnapshotRow[]
  okAtMs?: unknown
  checkedAtMs?: unknown
}

function findProvider(snapshot: Record<string, unknown>, providerID: string): ProviderRows | undefined {
  const providers = Array.isArray(snapshot.providers) ? snapshot.providers : undefined
  if (providers) {
    for (const candidate of providers) {
      if (!isRecord(candidate) || candidate.providerId !== providerID) continue
      const rows = Array.isArray(candidate.rows) ? (candidate.rows as SnapshotRow[]) : []
      return { rows, okAtMs: candidate.okAtMs, checkedAtMs: candidate.checkedAtMs }
    }
  }

  const entries = isRecord(snapshot.entries) ? Object.values(snapshot.entries) : []
  for (const candidate of entries) {
    if (!isRecord(candidate) || candidate.providerId !== providerID) continue
    const rows = Array.isArray(candidate.rows) ? (candidate.rows as SnapshotRow[]) : []
    return { rows, okAtMs: candidate.okAtMs, checkedAtMs: candidate.checkedAtMs }
  }
  return undefined
}

function withTimeout<T>(promise: Promise<T>, milliseconds: number): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`quota RPC timed out after ${milliseconds}ms`)), milliseconds)
    promise.then(
      (value) => {
        clearTimeout(timer)
        resolve(value)
      },
      (error: unknown) => {
        clearTimeout(timer)
        reject(error)
      },
    )
  })
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function number(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined
}

function round(value: number): number {
  return Math.round(value * 10) / 10
}
