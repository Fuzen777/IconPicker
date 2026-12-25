import { invoke } from "@tauri-apps/api/core"
import { getCurrentWebview } from "@tauri-apps/api/webview"
import type { ChangeOutcome } from "./bindings/ChangeOutcome"
import type { SessionView } from "./bindings/SessionView"

// The only file that calls Tauri.

export const currentView = () => invoke<SessionView>("current_view")

/** Opens a folder, or adds icon files to the open one's. Null when the paths hold neither. */
export const openPaths = (paths: string[]) => invoke<SessionView | null>("open_paths", { paths })

/** Opens what was copied in Explorer. Null when the clipboard holds nothing to open. */
export const paste = () => invoke<SessionView | null>("paste")

/** Gives the open folder a candidate's icon, or removes its icon when that is null. */
export const changeIcon = (candidate: number | null, elevated: boolean) =>
  invoke<ChangeOutcome>("change_icon", { candidate, elevated })

export const thumbnailAddress = (generation: number, index: number, size: number) =>
  `http://thumbnail.localhost/${generation}/${index}/${size}`

/** Follows files dragged from Explorer over the window. Gives a function that stops it. */
export function onFileDrag(setIsOver: (isOver: boolean) => void, onDrop: (paths: string[]) => void): () => void {
  const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "over") return
    setIsOver(payload.type === "enter")
    if (payload.type === "drop") onDrop(payload.paths)
  })
  return () => void listening.then((stop) => stop())
}
