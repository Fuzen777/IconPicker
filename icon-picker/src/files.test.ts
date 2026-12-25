import { expect, test } from "vitest"
import { actionFor, folderName } from "./files"

test("icon files go to the open folder, and a folder opens anywhere", () => {
  const files = { folder: null, iconFiles: ["D:\\a.png"] }
  const folder = { folder: "D:\\Game", iconFiles: [] }
  const both = { ...folder, ...{ iconFiles: files.iconFiles } }
  expect(actionFor(files, "single")).toBe("useAsIcon")
  expect(actionFor(files, "batch")).toBe("batch")
  expect(actionFor(files, "titleBar")).toBe("titleBar")
  expect(actionFor(files, "elsewhere")).toBe("nowhere")
  expect(actionFor(folder, "single")).toBe("openFolder")
  expect(actionFor(folder, "elsewhere")).toBe("openFolder")
  expect(actionFor(both, "single")).toBe("useAsIcon")
  expect(actionFor(both, "titleBar")).toBe("openFolder")
  expect(actionFor({ folder: null, iconFiles: [] }, "single")).toBe("none")
})

test("folders are named after their last part", () => {
  expect(folderName("D:\\Games\\Some Game")).toBe("Some Game")
  expect(folderName("D:\\")).toBe("D:\\")
  expect(folderName("\\\\server\\share\\")).toBe("share")
})
