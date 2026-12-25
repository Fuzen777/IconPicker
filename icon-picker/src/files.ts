import type { IconFileSelection } from "./bindings/IconFileSelection"
import { strings } from "./strings"

/**
 * Where files are dropped or pasted: Single, a row of Batch, the selected row's icons beside them, anywhere else in Batch, the
 * title bar over a page that takes files, My Icons' two sides, the builder opened from a folder, or any other page. A paste in
 * Batch without a selected row has nowhere to go.
 */
export type FilePlace =
  | "single"
  | "row"
  | "panel"
  | "batch"
  | "nothingSelected"
  | "titleBar"
  | "savedIcons"
  | "builder"
  | "builderDialog"
  | "elsewhere"

const takingPlaces: readonly FilePlace[] = ["single", "row", "panel", "builder", "builderDialog"]

/** What dropping or pasting files does. All but the first three do nothing, and say why. */
export type FileAction = "useAsIcon" | "startIcon" | "openFolder" | "batch" | "nothingSelected" | "titleBar" | "nowhere" | "none"

/** An icon file goes to what is open first; a folder opens anywhere but from the builder's dialog. */
export function actionFor({ folder, iconFiles }: IconFileSelection, place: FilePlace): FileAction {
  if (iconFiles.length > 0) {
    if (takingPlaces.includes(place)) return "useAsIcon"
    if (place === "savedIcons") return "startIcon"
  }
  if (place === "builderDialog") return "none"
  if (folder !== null) return "openFolder"
  if (iconFiles.length === 0) return "none"
  if (place === "batch" || place === "nothingSelected" || place === "titleBar") return place
  return "nowhere"
}

/** A folder's own name, or `D:\` for a drive. */
export function folderName(path: string): string {
  const name = path.split("\\").filter(Boolean).at(-1) ?? path
  return name.endsWith(":") ? `${name}\\` : name
}

/** A file's own name. */
export const fileName = (path: string) => path.split("\\").at(-1)!

/** What is open, in full: the folder's path, or how many libraries there are. */
export const titleOf = (folders: readonly string[]) =>
  folders.length === 1 ? folders[0] : strings.folder.allLibraries(folders.length)

/** What the open folder's tab says. */
export const tabNameOf = (folders: readonly string[]) =>
  folders.length === 1 ? folderName(folders[0]) : titleOf(folders)

/** The path, or every library's under how many there are. */
export const tooltipOfFolders = (folders: readonly string[]) =>
  folders.length === 1 ? folders[0] : [titleOf(folders), ...folders].join("\n")
