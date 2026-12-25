import { expect, test } from "vitest"
import {
  defaultWidth,
  myIconsList,
  nearestWidth,
  pickerPanel,
  singleColumn,
  widestIn,
  widthAfterKey,
  widthAfterMove,
} from "./columnWidth"

test("Single's column ends after a whole recent icon, and never gets narrower than five", () => {
  expect(defaultWidth(singleColumn)).toBe(340)
  expect(nearestWidth(singleColumn, 340)).toBe(340)
  expect(nearestWidth(singleColumn, 369)).toBe(340)
  expect(nearestWidth(singleColumn, 371)).toBe(400)
  expect(nearestWidth(singleColumn, 10)).toBe(340)
})

test("Batch's panel starts with three icons to a row, and goes down to one", () => {
  // The width the settings start with, in both apps.
  expect(defaultWidth(pickerPanel)).toBe(440)
  expect(nearestWidth(pickerPanel, 440)).toBe(440)
  expect(nearestWidth(pickerPanel, 10)).toBe(168)
})

test("My Icons starts with three icons to a row, and leaves the builder its room", () => {
  // The width the settings start with, in both apps.
  expect(defaultWidth(myIconsList)).toBe(360)
  expect(nearestWidth(myIconsList, 10)).toBe(128)
  expect(widestIn(myIconsList, 712)).toBe(360)
})

test("the other column keeps its room", () => {
  expect(widestIn(singleColumn, 1072)).toBe(700)
  expect(widestIn(singleColumn, 712)).toBe(340)
  expect(widestIn(singleColumn, 0)).toBe(340)
  expect(widestIn(pickerPanel, 1072)).toBe(712)
  expect(widestIn(pickerPanel, 712)).toBe(304)
})

test("arrows move the divider by one tile, whichever side its column is on", () => {
  expect(widthAfterKey(singleColumn, 400, "ArrowRight")).toBe(460)
  expect(widthAfterKey(singleColumn, 400, "ArrowLeft")).toBe(340)
  expect(widthAfterKey(singleColumn, 340, "ArrowLeft")).toBe(340)
  expect(widthAfterKey(pickerPanel, 440, "ArrowRight")).toBe(304)
  expect(widthAfterKey(pickerPanel, 440, "ArrowLeft")).toBe(576)
  expect(widthAfterKey(singleColumn, 400, "Enter")).toBeNull()
})

test("dragging to the right widens the column on the left and narrows the one on the right", () => {
  expect(widthAfterMove(singleColumn, 340, 100)).toBe(460)
  expect(widthAfterMove(pickerPanel, 440, 100)).toBe(304)
})
