import { expect, test } from "vitest"
import { nearestWidth, widestIn, widthAfterKey } from "./columnWidth"

test("the column ends after a whole recent icon, and never gets narrower than five", () => {
  expect(nearestWidth(340)).toBe(340)
  expect(nearestWidth(369)).toBe(340)
  expect(nearestWidth(371)).toBe(400)
  expect(nearestWidth(10)).toBe(340)
})

test("the picker keeps its room", () => {
  expect(widestIn(1072)).toBe(700)
  expect(widestIn(712)).toBe(340)
  expect(widestIn(0)).toBe(340)
})

test("arrows move the divider by one icon", () => {
  expect(widthAfterKey(400, "ArrowRight")).toBe(460)
  expect(widthAfterKey(400, "ArrowLeft")).toBe(340)
  expect(widthAfterKey(340, "ArrowLeft")).toBe(340)
  expect(widthAfterKey(400, "Enter")).toBeNull()
})
