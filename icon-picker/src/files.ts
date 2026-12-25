import type { IconFileSelection } from "./bindings/IconFileSelection"
import { strings } from "./strings"

/**
 * Where files are dropped or pasted: Single, a row of Batch, the selected row's icons beside them, anywhere else in Batch, the
 * title bar over a folder's page, or a page without a folder. A paste in Batch without a selected row has nowhere to go.
 */
export type FilePlace = "single" | "row" | "panel" | "batch" | "nothingSelected" | "titleBar" | "elsewhere"

/** What dropping or pasting files does. All but the first two do nothing, and say why. */
export type FileAction = "useAsIcon" | "openFolder" | "batch" | "nothingSelected" | "titleBar" | "nowhere" | "none"

/** An icon file goes to the open folder first; a folder opens anywhere. */
export function actionFor({ folder, iconFiles }: IconFileSelection, place: FilePlace): FileAction {
  const takesFiles = place === "single" || place === "row" || place === "panel"
  if (iconFiles.length > 0 && takesFiles) return "useAsIcon"
  if (folder !== null) return "openFolder"
  if (iconFiles.length === 0 || takesFiles) return "none"
  return place === "elsewhere" ? "nowhere" : place
}

/** A folder's own name, or `D:\` for a drive. */
export function folderName(path: string): string {
  const name = path.split("\\").filter(Boolean).at(-1) ?? path
  return name.endsWith(":") ? `${name}\\` : name
}

/** What is open, in full: the folder's path, or how many libraries there are. */
export const titleOf = (folders: readonly string[]) =>
  folders.length === 1 ? folders[0] : strings.folder.allLibraries(folders.length)

/** What the open folder's tab says. */
export const tabNameOf = (folders: readonly string[]) =>
  folders.length === 1 ? folderName(folders[0]) : titleOf(folders)

/** The path, or every library's under how many there are. */
export const tooltipOfFolders = (folders: readonly string[]) =>
  folders.length === 1 ? folders[0] : [titleOf(folders), ...folders].join("\n")
