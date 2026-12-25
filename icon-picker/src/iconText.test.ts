import { expect, test } from "vitest"
import type { FolderIconState } from "./bindings/FolderIconState"
import type { IconView } from "./bindings/IconView"
import { describeNewIcon, describeState, pathFrom, tooltipOf } from "./iconText"

const icon = (detail: IconView["detail"], origin: IconView["origin"]): IconView => ({
  id: 1,
  name: "Game",
  badge: "exe",
  detail,
  origin,
})

test("a tile's tooltip says where the icon comes from and its size", () => {
  const file = { type: "file", path: "bin\\Game.exe" } as const
  expect(tooltipOf(icon({ type: "icon", size: 256, number: null }, file))).toBe("bin\\Game.exe\n256 px")
  expect(tooltipOf(icon({ type: "icon", size: 48, number: 3 }, file))).toBe("bin\\Game.exe\n48 px · icon 3")
  const shortcut = { type: "shortcut", path: "Game.lnk", iconFile: "D:\\Game.exe" } as const
  expect(tooltipOf(icon({ type: "scalable" }, shortcut))).toBe("Game.lnk → D:\\Game.exe\nScalable")
  const recent = { type: "recent", path: "D:\\a.png" } as const
  expect(tooltipOf(icon({ type: "picture", width: 64, height: 32 }, recent))).toBe(
    "D:\\a.png, used recently\n64 × 32 px",
  )
})

test("a built icon says whether My Icons has it", () => {
  const size = { type: "icon", size: 256, number: null } as const
  expect(tooltipOf(icon(size, { type: "built", isSaved: true }))).toBe("Game, from My Icons\n256 px")
  expect(tooltipOf(icon(size, { type: "built", isSaved: false }))).toBe("Game, built for this folder\n256 px")
})

test("paths inside the folder start from it", () => {
  expect(pathFrom("D:\\Game", "d:\\game\\bin\\a.exe")).toBe("bin\\a.exe")
  expect(pathFrom("D:\\Game", "D:\\Game 2\\a.exe")).toBe("D:\\Game 2\\a.exe")
  expect(pathFrom("D:\\", "D:\\a.exe")).toBe("a.exe")
})

test("a folder's icon is described, what is wrong with it first", () => {
  const state: FolderIconState = {
    kind: "linked",
    isBroken: false,
    iconSetting: "Game.exe,0",
    iconPath: "D:\\Game\\Game.exe",
    iconIndex: 0,
    isMissingFromShortcut: false,
  }
  const describe = (changed: Partial<FolderIconState>) => describeState({ ...state, ...changed }, "D:\\Game")
  expect(describe({})).toBe("Linked to Game.exe.")
  expect(describe({ kind: "external", iconPath: null })).toBe("From Game.exe,0.")
  expect(describe({ kind: "none" })).toBe("Standard folder icon.")
  expect(describe({ isMissingFromShortcut: true })).toContain("the shortcut may still show")
  expect(describe({ isBroken: true, isMissingFromShortcut: true })).toContain("its file is missing")
})

test("the new icon says what applying does", () => {
  const newIcon = { id: 1, isConverted: false, link: null, breaksAtUpdate: false }
  expect(describeNewIcon(null)).toBe("Pick an icon on the right.")
  expect(describeNewIcon(newIcon)).toContain("Will be copied")
  expect(describeNewIcon({ ...newIcon, isConverted: true })).toContain("Will be converted")
  expect(describeNewIcon({ ...newIcon, link: "bin\\Game.exe" })).toBe("Will be linked to bin\\Game.exe.")
})
