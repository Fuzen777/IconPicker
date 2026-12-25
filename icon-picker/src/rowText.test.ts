import { expect, test } from "vitest"
import type { RowView } from "./bindings/RowView"
import { describeRow, rowName } from "./rowText"

const row: RowView = {
  id: 1,
  library: 0,
  name: "Game",
  folder: "D:\\Games\\Game",
  isShortcut: false,
  icon: null,
  hasWorkingIcon: false,
  newIcon: null,
  search: "searched",
  isTicked: false,
  canTick: false,
  breaksAtUpdate: false,
  outcome: null,
}
const newIcon = { id: 2, origin: "bin\\Game.exe" }

test("a row says where its icon comes from, or why it has none", () => {
  expect(describeRow({ ...row, search: "searching" }).text).toBe("Searching…")
  expect(describeRow(row).text).toBe("No icon found")
  expect(describeRow({ ...row, search: "notSearched" }).text).toBe("Not searched")
  expect(describeRow({ ...row, newIcon })).toEqual({ text: "From bin\\Game.exe", tone: null })
  // Picked by hand before its search's turn came.
  expect(describeRow({ ...row, newIcon, search: "searching" }).text).toBe("From bin\\Game.exe")
})

test("a row says what became of its change", () => {
  const after = (outcome: NonNullable<RowView["outcome"]>["outcome"], isRemoval = false) =>
    describeRow({ ...row, newIcon, outcome: { isRemoval, outcome } })
  expect(after({ result: "applied" })).toEqual({ text: "Icon set", tone: "success" })
  expect(after({ result: "applied" }, true).text).toBe("Icon removed")
  expect(after({ result: "refused" })).toEqual({ text: "Needs admin rights", tone: "warning" })
  expect(after({ result: "failed", problem: "noIcon", message: "x" })).toEqual({
    text: "Failed: the file has no readable icon",
    tone: "error",
  })
})

test("a shortcut's row says it is one", () => {
  expect(rowName(row)).toBe("Game")
  expect(rowName({ ...row, isShortcut: true })).toBe("Game (Shortcut)")
})
