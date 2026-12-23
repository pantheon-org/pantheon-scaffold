/** Whether a value is a positive whole number, as an issue or pull request number is. */
export const isIssueNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isInteger(value) && value > 0
