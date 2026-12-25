import { expect, test } from "vitest"
import { parseColor, presetColors } from "./colors"

test("typed colors are read with or without their #, in three digits or six", () => {
  expect(parseColor(" 0078d4 ")).toBe("#0078D4")
  expect(parseColor("#fA0")).toBe("#FFAA00")
  expect(parseColor("#12345")).toBeNull()
  expect(parseColor("green")).toBeNull()
  for (const color of presetColors) expect(parseColor(color)).toBe(color)
})
