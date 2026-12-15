export const oneLine = (value: string | undefined): string => {
  return (value ?? "").replace(/\s+/g, " ").trim()
}
