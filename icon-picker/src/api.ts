import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import { getCurrentWebview } from "@tauri-apps/api/webview"
import type { AppTheme } from "./bindings/AppTheme"
import type { ChangeOutcome } from "./bindings/ChangeOutcome"
import type { DataMoveReport } from "./bindings/DataMoveReport"
import type { IconFileSelection } from "./bindings/IconFileSelection"
import type { IconTarget } from "./bindings/IconTarget"
import type { SessionView } from "./bindings/SessionView"
import type { SettingsView } from "./bindings/SettingsView"

// The only file that calls Tauri.

/** Shows the window, which starts hidden so it never shows empty. */
export const showWindow = () => invoke<void>("show_window")

/** Notes an unexpected error in the error log. Gives the log's path. */
export const logError = (message: string) => invoke<string>("log_error", { message })

export const loadSettings = () => invoke<SettingsView>("settings")
export const saveTheme = (theme: AppTheme) => invoke<void>("save_theme", { theme })
export const saveIconTarget = (iconTarget: IconTarget) => invoke<void>("save_icon_target", { iconTarget })

/** Closes the app and opens it again with its data moved. Comes back only when that couldn't start. */
export const moveData = (toPortable: boolean) => invoke<void>("move_data", { toPortable })

/** How the move went, when this start of the app is the one that moved its data. */
export const loadDataMoveReport = () => invoke<DataMoveReport | null>("data_move_report")

export const restartExplorer = () => invoke<void>("restart_explorer")

/** Asks for a folder. Null when that is cancelled. */
export const chooseFolder = () => invoke<string | null>("choose_folder")

export const currentView = () => invoke<SessionView>("current_view")

/** Opens a folder, or the one a shortcut leads to. Null when it isn't there. */
export const openFolder = (path: string) => invoke<SessionView | null>("open_folder", { path })

/** Offers files' icons for the open folder. Null when none of them holds one. */
export const addIconFiles = (files: string[]) => invoke<SessionView | null>("add_icon_files", { files })

/** Sorts paths into a folder and icon files. */
export const sortPaths = (paths: string[]) => invoke<IconFileSelection>("sort_paths", { paths })

/** The folder and icon files among what was copied. */
export const readClipboard = () => invoke<IconFileSelection>("read_clipboard")

/** Gives the open folder a candidate's icon, or removes its icon when that is null. */
export const changeIcon = (candidate: number | null, elevated: boolean) =>
  invoke<ChangeOutcome>("change_icon", { candidate, elevated })

export const thumbnailAddress = (generation: number, index: number, size: number) =>
  `http://thumbnail.localhost/${generation}/${index}/${size}`

/** Follows the folders launches ask for, this one's included. Gives a function that stops it. */
export function onFolderRequested(open: (path: string) => void): () => void {
  const take = async () => {
    const path = await invoke<string | null>("take_requested_folder")
    if (path !== null) open(path)
  }
  const listening = listen("folder-requested", () => void take())
  // Once listening, so a folder asked for in between isn't missed.
  void listening.then(take)
  return () => void listening.then((stop) => stop())
}

type FileDragHandlers = { onEnter: (paths: string[]) => void; onLeave: () => void; onDrop: (paths: string[]) => void }

/** Follows files dragged from Explorer over the window. Gives a function that stops it. */
export function onFileDrag({ onEnter, onLeave, onDrop }: FileDragHandlers): () => void {
  const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "enter") onEnter(payload.paths)
    else if (payload.type === "drop") onDrop(payload.paths)
    else if (payload.type === "leave") onLeave()
  })
  return () => void listening.then((stop) => stop())
}
