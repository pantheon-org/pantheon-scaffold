import { NUMERIC, PLAIN, RESERVED } from "./constants"

export const yamlString = (value: string): string => {
  if (PLAIN.test(value) && !RESERVED.test(value) && !NUMERIC.test(value)) return value
  return JSON.stringify(value)
}
