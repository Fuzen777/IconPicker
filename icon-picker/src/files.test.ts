import { expect, test } from "vitest"
import { actionFor, folderName } from "./files"

test("icon files go to the open folder, and a folder opens anywhere", () => {
  const files = { folder: null, iconFiles: ["D:\\a.png"] }
  const folder = { folder: "D:\\Game", iconFiles: [] }
  const both = { ...folder, ...{ iconFiles: files.iconFiles } }
  expect(actionFor(files, "folder")).toBe("useAsIcon")
  expect(actionFor(files, "home")).toBe("nowhere")
  expect(actionFor(folder, "folder")).toBe("openFolder")
  expect(actionFor(folder, "settings")).toBe("openFolder")
  expect(actionFor(both, "folder")).toBe("useAsIcon")
  expect(actionFor(both, "home")).toBe("openFolder")
  expect(actionFor({ folder: null, iconFiles: [] }, "folder")).toBe("none")
})

test("folders are named after their last part", () => {
  expect(folderName("D:\\Games\\Some Game")).toBe("Some Game")
  expect(folderName("D:\\")).toBe("D:\\")
  expect(folderName("\\\\server\\share\\")).toBe("share")
})
