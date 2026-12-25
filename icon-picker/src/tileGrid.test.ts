import { expect, test } from "vitest"
import { builtInIconTile, columnsIn, drawnTiles, heightOf, iconTile, placeOf, rowAt, savedIconTile, tileAfterKey } from "./tileGrid"

test("tiles fill the width, with one column at least", () => {
  expect(columnsIn(iconTile, 0)).toBe(1)
  expect(columnsIn(iconTile, 4 + 3 * 128 + 2 * 8 + 4)).toBe(3)
  expect(columnsIn(iconTile, 4 + 3 * 128 + 2 * 8 + 3)).toBe(2)
  expect(placeOf(iconTile, 4, 3)).toEqual({ left: 4 + 136, top: 4 + 140 })
  expect(heightOf(iconTile, 4, 3)).toBe(4 + 132 + 8 + 132 + 4)
  expect(rowAt(iconTile, 4 + 140)).toBe(1)
})

test("smaller tiles make more columns", () => {
  expect(columnsIn(savedIconTile, 348)).toBe(3)
  expect(columnsIn(builtInIconTile, 348)).toBe(5)
  expect(heightOf(builtInIconTile, 0, 5)).toBe(8)
})

test("only tiles near the view are drawn, and the keyboard's own", () => {
  const view = { count: 3000, columns: 3, firstRow: 100, height: 280 }
  const drawn = drawnTiles(iconTile, view, 0)
  expect(drawn[0]).toBe(97 * 3)
  expect(drawn.at(-2)).toBe(106 * 3 - 1)
  expect(drawn.at(-1)).toBe(0)
  expect(drawnTiles(iconTile, view, 300)).not.toContain(0)
  expect(drawnTiles(iconTile, { count: 2, columns: 3, firstRow: 0, height: 280 }, 0)).toEqual([0, 1])
})

test("arrows stay inside the grid", () => {
  expect(tileAfterKey(4, "ArrowUp", 3, 8)).toBe(1)
  expect(tileAfterKey(4, "ArrowDown", 3, 8)).toBe(7)
  expect(tileAfterKey(5, "ArrowDown", 3, 8)).toBe(5)
  expect(tileAfterKey(0, "ArrowLeft", 3, 8)).toBe(0)
  expect(tileAfterKey(4, "Home", 3, 8)).toBe(0)
  expect(tileAfterKey(4, "End", 3, 8)).toBe(7)
  expect(tileAfterKey(4, "Enter", 3, 8)).toBeNull()
})
