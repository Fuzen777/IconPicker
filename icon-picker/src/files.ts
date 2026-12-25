import type { IconFileSelection } from "./bindings/IconFileSelection"

/** Where files are dropped or pasted: Single, Batch, the title bar over either, or a page without a folder. */
export type FilePlace = "single" | "batch" | "titleBar" | "elsewhere"

/** What dropping or pasting files does. The last four do nothing, and say why. */
export type FileAction = "useAsIcon" | "openFolder" | "batch" | "titleBar" | "nowhere" | "none"

/** An icon file goes to the open folder first; a folder opens anywhere. */
export function actionFor({ folder, iconFiles }: IconFileSelection, place: FilePlace): FileAction {
  if (iconFiles.length > 0 && place === "single") return "useAsIcon"
  if (folder !== null) return "openFolder"
  if (iconFiles.length === 0) return "none"
  return place === "batch" || place === "titleBar" ? place : "nowhere"
}

/** A folder's own name, or `D:\` for a drive. */
export function folderName(path: string): string {
  const name = path.split("\\").filter(Boolean).at(-1) ?? path
  return name.endsWith(":") ? `${name}\\` : name
}
