import { expect, test } from "vitest"
import { drawnItems, HEADING_HEIGHT, layOut, ROW_HEIGHT, rowAfterKey } from "./rowPlacement"

const rows = (...libraries: number[]) => libraries.map((library) => ({ library }))

test("each library that has rows gets a heading", () => {
  const { items, places, height } = layOut(rows(0, 0, 2), true)
  expect(items).toEqual([
    { top: 0, heading: 0 },
    { top: HEADING_HEIGHT, row: 0 },
    { top: HEADING_HEIGHT + ROW_HEIGHT, row: 1 },
    { top: HEADING_HEIGHT + 2 * ROW_HEIGHT, heading: 2 },
    { top: 2 * HEADING_HEIGHT + 2 * ROW_HEIGHT, row: 2 },
  ])
  expect(places).toEqual([1, 2, 4])
  expect(height).toBe(2 * HEADING_HEIGHT + 3 * ROW_HEIGHT)
  expect(layOut(rows(0, 0), false).items).toEqual([
    { top: 0, row: 0 },
    { top: ROW_HEIGHT, row: 1 },
  ])
})

test("only the rows near the view are drawn, and the one with the keyboard", () => {
  const layout = layOut(rows(...Array<number>(1000).fill(0)), false)
  const drawn = (top: number, keyboardRow: number) =>
    drawnItems(layout, top, 560, keyboardRow).map((item) => ("row" in item ? item.row : -1))
  expect(drawn(0, 0)).toEqual(Array.from({ length: 16 }, (_, row) => row))
  const middle = drawn(500 * ROW_HEIGHT, 3)
  expect([middle[0], middle.at(-2), middle.at(-1)]).toEqual([494, 515, 3])
  expect(drawn(990 * ROW_HEIGHT, 999).at(-1)).toBe(999)
  expect(drawnItems(layOut([], false), 0, 560, 0)).toEqual([])
})

test("keys move from row to row and stop at the ends", () => {
  expect(rowAfterKey(3, "ArrowDown", 560, 10)).toBe(4)
  expect(rowAfterKey(9, "ArrowDown", 560, 10)).toBe(9)
  expect(rowAfterKey(0, "ArrowUp", 560, 10)).toBe(0)
  expect(rowAfterKey(20, "PageDown", 560, 100)).toBe(29)
  expect(rowAfterKey(4, "End", 560, 10)).toBe(9)
  expect(rowAfterKey(4, "Home", 560, 10)).toBe(0)
  expect(rowAfterKey(4, "Enter", 560, 10)).toBeNull()
})
