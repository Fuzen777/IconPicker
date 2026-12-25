import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import { getCurrentWebview } from "@tauri-apps/api/webview"
import type { AppTheme } from "./bindings/AppTheme"
import type { DataMoveReport } from "./bindings/DataMoveReport"
import type { FolderView } from "./bindings/FolderView"
import type { IconFileSelection } from "./bindings/IconFileSelection"
import type { IconTarget } from "./bindings/IconTarget"
import type { OpenMode } from "./bindings/OpenMode"
import type { SettingsView } from "./bindings/SettingsView"

// The only file that calls Tauri.

/** Shows the window, which starts hidden so it never shows empty. */
export const showWindow = () => invoke<void>("show_window")

/** Notes an unexpected error in the error log. Gives the log's path. */
export const logError = (message: string) => invoke<string>("log_error", { message })

export const loadSettings = () => invoke<SettingsView>("settings")
export const saveTheme = (theme: AppTheme) => invoke<void>("save_theme", { theme })
export const saveIconTarget = (iconTarget: IconTarget) => invoke<void>("save_icon_target", { iconTarget })
export const saveSingleColumnWidth = (width: number) => invoke<void>("save_single_column_width", { width })

/** Closes the app and opens it again with its data moved. Comes back only when that couldn't start. */
export const moveData = (toPortable: boolean) => invoke<void>("move_data", { toPortable })

/** How the move went, when this start of the app is the one that moved its data. */
export const loadDataMoveReport = () => invoke<DataMoveReport | null>("data_move_report")

export const restartExplorer = () => invoke<void>("restart_explorer")

/** Asks for a folder. Null when that is cancelled. */
export const chooseFolder = () => invoke<string | null>("choose_folder")

/** The open folder, null when there is none. */
type Folder = Promise<FolderView | null>

// Each of these gives the folder as it is afterwards. Icons and pickers are named by their IDs.

export const currentFolder = (): Folder => invoke("current_folder")

/** Whether a path is a folder, or a shortcut to one. */
export const isFolder = (path: string) => invoke<boolean>("is_folder", { path })

/** Opens a folder, or the one a shortcut leads to. Null when it isn't there. What it holds comes with `onFolderChanged`. */
export const openFolder = (path: string): Folder => invoke("open_folder", { path })

export const switchMode = (mode: OpenMode): Folder => invoke("switch_mode", { mode })

export const pickIcon = (picker: number, icon: number): Folder => invoke("pick_icon", { picker, icon })
export const pickRecentIcon = (picker: number, icon: number): Folder => invoke("pick_recent_icon", { picker, icon })
export const removeRecentIcon = (icon: number): Folder => invoke("remove_recent_icon", { icon })

/** Adds files' icons to a picker, and picks the first. */
export const addIconFiles = (picker: number, files: string[]): Folder => invoke("add_icon_files", { picker, files })

/** Asks for a file, and picks its icon or shows those it holds. Null when that is cancelled. */
export const browseForIcon = (picker: number, kindName: string): Folder =>
  invoke("browse_for_icon", { picker, kindName })

/** Goes back from a file's icons to the folder's. */
export const leaveModule = (picker: number): Folder => invoke("leave_module", { picker })
export const showAllIcons = (picker: number): Folder => invoke("show_all_icons", { picker })
export const dismissFilesWithoutIcon = (picker: number): Folder => invoke("dismiss_files_without_icon", { picker })
export const includeShortcuts = (picker: number, includesShortcuts: boolean): Folder =>
  invoke("include_shortcuts", { picker, includesShortcuts })

/** Gives the open folder the icon picked. */
export const applyIcon = (): Folder => invoke("apply_icon")
export const removeIcon = (): Folder => invoke("remove_icon")

/** Makes the changes Windows refused again, in a short-lived elevated copy of the app. */
export const retryAsAdmin = (): Folder => invoke("retry_as_admin")
export const dismissReport = (picker: number): Folder => invoke("dismiss_report", { picker })

/** Follows what the app does to the open folder by itself, such as finding its icons. Gives a function that stops it. */
export function onFolderChanged(receive: (folder: FolderView) => void): () => void {
  const listening = listen<FolderView>("folder-changed", ({ payload }) => receive(payload))
  return () => void listening.then((stop) => stop())
}

/** Sorts paths into a folder and icon files. */
export const sortPaths = (paths: string[]) => invoke<IconFileSelection>("sort_paths", { paths })

/** The folder and icon files among what was copied. */
export const readClipboard = () => invoke<IconFileSelection>("read_clipboard")

/** The picture of an icon, or of the open folder's own, `size` pixels wide. */
export const pictureAddress = (id: number, size: number) => `http://thumbnail.localhost/${id}/${size}`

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

type FileDragHandlers = {
  onEnter: (paths: string[]) => void
  /** Follows the pointer's height in the window, from the moment it enters. */
  onMove: (y: number) => void
  onLeave: () => void
  onDrop: (paths: string[], y: number) => void
}

/** Follows files dragged from Explorer over the window. Gives a function that stops it. */
export function onFileDrag({ onEnter, onMove, onLeave, onDrop }: FileDragHandlers): () => void {
  const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "leave") return onLeave()
    // Tauri counts in the screen's pixels.
    const y = payload.position.y / window.devicePixelRatio
    if (payload.type === "drop") return onDrop(payload.paths, y)
    if (payload.type === "enter") onEnter(payload.paths)
    onMove(y)
  })
  return () => void listening.then((stop) => stop())
}
