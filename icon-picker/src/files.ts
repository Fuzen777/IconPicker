import type { IconFileSelection } from "./bindings/IconFileSelection"
import type { Page } from "./navigation"

/** What dropping or pasting files does. `nowhere`: they could be an icon, but the page has nothing to give it to. */
export type FileAction = "useAsIcon" | "openFolder" | "nowhere" | "none"

/** An icon file goes to the open folder first; a folder opens anywhere. */
export function actionFor({ folder, iconFiles }: IconFileSelection, page: Page): FileAction {
  if (iconFiles.length > 0 && page === "folder") return "useAsIcon"
  if (folder !== null) return "openFolder"
  return iconFiles.length > 0 ? "nowhere" : "none"
}

/** A folder's own name, or `D:\` for a drive. */
export function folderName(path: string): string {
  const name = path.split("\\").filter(Boolean).at(-1) ?? path
  return name.endsWith(":") ? `${name}\\` : name
}
