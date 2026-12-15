import { clamp } from "./clamp"

export const clampedList = (values: string[], maximum: number): string[] => {
  const result: string[] = []
  for (const value of values) {
    const clamped = clamp(value, maximum)
    if (clamped) result.push(clamped)
  }
  return result
}
