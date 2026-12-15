/** `20261214T025300Z` from an ISO timestamp, for the file name. */
export const fileStamp = (iso: string): string => {
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return "00000000T000000Z"
  return date.toISOString().replace(/[-:]/g, "").replace(/\.\d{3}/, "")
}
