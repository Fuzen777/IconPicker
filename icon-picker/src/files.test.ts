import { expect, test } from "vitest"
import { actionFor, folderName, tabNameOf, tooltipOfFolders } from "./files"

test("icon files go to the open folder, and a folder opens anywhere", () => {
  const files = { folder: null, iconFiles: ["D:\\a.png"] }
  const folder = { folder: "D:\\Game", iconFiles: [] }
  const both = { ...folder, ...{ iconFiles: files.iconFiles } }
  expect(actionFor(files, "single")).toBe("useAsIcon")
  expect(actionFor(files, "row")).toBe("useAsIcon")
  expect(actionFor(files, "panel")).toBe("useAsIcon")
  expect(actionFor(files, "batch")).toBe("batch")
  expect(actionFor(files, "nothingSelected")).toBe("nothingSelected")
  expect(actionFor(folder, "row")).toBe("openFolder")
  expect(actionFor(files, "titleBar")).toBe("titleBar")
  expect(actionFor(files, "elsewhere")).toBe("nowhere")
  expect(actionFor(folder, "single")).toBe("openFolder")
  expect(actionFor(folder, "elsewhere")).toBe("openFolder")
  expect(actionFor(both, "single")).toBe("useAsIcon")
  expect(actionFor(both, "titleBar")).toBe("openFolder")
  expect(actionFor({ folder: null, iconFiles: [] }, "single")).toBe("none")
})

test("the builder takes files, and the saved icons start a new icon with one", () => {
  const files = { folder: null, iconFiles: ["D:\\a.svg"] }
  const folder = { folder: "D:\\Game", iconFiles: [] }
  expect(actionFor(files, "builder")).toBe("useAsIcon")
  expect(actionFor(files, "savedIcons")).toBe("startIcon")
  expect(actionFor(folder, "savedIcons")).toBe("openFolder")
  expect(actionFor(files, "builderDialog")).toBe("useAsIcon")
  expect(actionFor(folder, "builderDialog")).toBe("none")
})

test("folders are named after their last part", () => {
  expect(folderName("D:\\Games\\Some Game")).toBe("Some Game")
  expect(folderName("D:\\")).toBe("D:\\")
  expect(folderName("\\\\server\\share\\")).toBe("share")
})

test("several libraries go by their count", () => {
  const libraries = ["D:\\Games", "E:\\"]
  expect(tabNameOf(["D:\\Games"])).toBe("Games")
  expect(tabNameOf(libraries)).toBe("All Libraries (2)")
  expect(tooltipOfFolders(libraries)).toBe("All Libraries (2)\nD:\\Games\nE:\\")
})
