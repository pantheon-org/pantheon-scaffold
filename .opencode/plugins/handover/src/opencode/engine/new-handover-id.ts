import { fileStamp } from "../../core/document"

export const newHandoverId = (iso: string): string => {
  return `ho-${fileStamp(iso)}-${Math.random().toString(16).slice(2, 8)}`
}
