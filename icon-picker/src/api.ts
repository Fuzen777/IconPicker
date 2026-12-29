import type { FileAssociationsStatus } from "@fuzen/ui/core"
import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import { getCurrentWebview } from "@tauri-apps/api/webview"
import type { AppTheme } from "./bindings/AppTheme"
import type { Backdrops } from "./bindings/Backdrops"
import type { BrowseResult } from "./bindings/BrowseResult"
import type { BuilderChange } from "./bindings/BuilderChange"
import type { BuilderPlace } from "./bindings/BuilderPlace"
import type { BuilderView } from "./bindings/BuilderView"
import type { BuiltInIconStyle } from "./bindings/BuiltInIconStyle"
import type { BuiltInIconView } from "./bindings/BuiltInIconView"
import type { CopiedPart } from "./bindings/CopiedPart"
import type { DataMoveReport } from "./bindings/DataMoveReport"
import type { FolderView } from "./bindings/FolderView"
import type { IconFileSelection } from "./bindings/IconFileSelection"
import type { IconTarget } from "./bindings/IconTarget"
import type { ExeReport } from "./bindings/ExeReport"
import type { InspectedExe } from "./bindings/InspectedExe"
import type { LibraryView } from "./bindings/LibraryView"
import type { OpenMode } from "./bindings/OpenMode"
import type { PatchChoices } from "./bindings/PatchChoices"
import type { PatchedAppChange } from "./bindings/PatchedAppChange"
import type { PatchedAppView } from "./bindings/PatchedAppView"
import type { RightClickEntryState } from "./bindings/RightClickEntryState"
import type { RowFilters } from "./bindings/RowFilters"
import type { SavedIconView } from "./bindings/SavedIconView"
import type { SettingsView } from "./bindings/SettingsView"
import type { UpdateMode } from "./bindings/UpdateMode"

// The only file that calls Tauri.

/** Shows the window, which starts hidden so it never shows empty. */
export const showWindow = () => invoke<void>("show_window")

/** Notes an unexpected error in the error log. Gives the log's path. */
export const logError = (message: string) => invoke<string>("log_error", { message })

export const loadSettings = () => invoke<SettingsView>("settings")
/** What opens each file type the app can open. */
export const loadFileTypes = () => invoke<FileAssociationsStatus>("file_types")
/** Has the ticked file types open with the app, and gives the others back. */
export const saveFileTypes = (ticked: string[]) => invoke<FileAssociationsStatus>("save_file_types", { ticked })
/** Opens Windows' page for the app's file types. */
export const openDefaultApps = () => invoke<void>("open_default_apps")
export const saveTheme = (theme: AppTheme) => invoke<void>("save_theme", { theme })
export const saveIconTarget = (iconTarget: IconTarget) => invoke<void>("save_icon_target", { iconTarget })
export const saveMyIconsListWidth = (width: number) => invoke<void>("save_my_icons_list_width", { width })
export const savePickerPanelWidth = (width: number) => invoke<void>("save_picker_panel_width", { width })
export const saveSingleColumnWidth = (width: number) => invoke<void>("save_single_column_width", { width })

/** Adds the right-click entry or points it at this copy, or takes it away. Gives how it is then. */
export const saveRightClickEntry = (isOn: boolean) =>
  invoke<RightClickEntryState>("save_right_click_entry", { isOn })

/** Remembers that this version's changes were seen. */
export const seeWhatsNew = () => invoke<void>("see_whats_new")
export const saveShowsWhatsNew = (shows: boolean) => invoke<void>("save_shows_whats_new", { shows })
export const saveUpdateMode = (mode: UpdateMode) => invoke<void>("save_update_mode", { mode })
export const setUnsavedWork = (hasUnsaved: boolean) => invoke<void>("set_unsaved_work", { hasUnsaved })

export const openWebPage = (address: string) => invoke<void>("open_web_page", { address })
export const openDataFolder = () => invoke<void>("open_data_folder")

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

/** Opens libraries in Batch as one list, without those that aren't there. Null when that leaves none. */
export const openLibraries = (libraries: string[]): Folder => invoke("open_libraries", { libraries })

export const switchMode = (mode: OpenMode): Folder => invoke("switch_mode", { mode })

/** Turns Batch's search at any depth on or off, and starts over. */
export const searchDeep = (isDeep: boolean): Folder => invoke("search_deep", { isDeep })

/** Keeps the open folder in the libraries, or takes it out. */
export const setLibrary = (isLibrary: boolean): Folder => invoke("set_library", { isLibrary })

/** Stops Batch's search, and keeps what it found so far. */
export const cancelSearch = (): Folder => invoke("cancel_search")

let lastRowChange: Promise<unknown> = Promise.resolve()

/** Changes Batch's rows one at a time: the app could otherwise do two quick ones the wrong way round. */
function changeRows(command: string, values?: Record<string, unknown>): Folder {
  const change = lastRowChange.then(() => invoke<FolderView | null>(command, values))
  lastRowChange = change.catch(() => {})
  return change
}

// A row goes by the ID of its picker.

export const selectRow = (row: number) => changeRows("select_row", { row })
export const tickRow = (row: number, isTicked: boolean) => changeRows("tick_row", { row, isTicked })
export const toggleAllRows = () => changeRows("toggle_all_rows")
/** Lists the rows the filters hide too, until a filter changes. */
export const showHiddenRows = () => changeRows("show_hidden_rows")
export const filterRows = (filters: RowFilters) => changeRows("filter_rows", { filters })

export const pickIcon = (picker: number, icon: number): Folder => invoke("pick_icon", { picker, icon })
export const pickRecentIcon = (picker: number, icon: number): Folder => invoke("pick_recent_icon", { picker, icon })
export const removeRecentIcon = (icon: number): Folder => invoke("remove_recent_icon", { icon })

/** Adds files' icons to a picker, and picks the first. */
export const addIconFiles = (picker: number, files: string[]): Folder => invoke("add_icon_files", { picker, files })

/** Asks for a file, and picks its icon or shows those it holds. An SVG goes to the folder's builder. */
export const browseForIcon = (picker: number, kindName: string) =>
  invoke<BrowseResult>("browse_for_icon", { picker, kindName })

/** Goes back from a file's icons to the folder's. */
export const leaveModule = (picker: number): Folder => invoke("leave_module", { picker })
export const showAllIcons = (picker: number): Folder => invoke("show_all_icons", { picker })
export const dismissFilesWithoutIcon = (picker: number): Folder => invoke("dismiss_files_without_icon", { picker })
export const includeShortcuts = (includesShortcuts: boolean): Folder =>
  invoke("include_shortcuts", { includesShortcuts })

/** Gives the open folder the icon picked, or every ticked row its own. */
export const applyIcons = (): Folder => invoke("apply_icons")
/** Takes off the icons of these rows, those still ticked. */
export const removeRowIcons = (rows: number[]): Folder => invoke("remove_row_icons", { rows })
export const removeIcon = (): Folder => invoke("remove_icon")

/** Makes the changes Windows refused again, in a short-lived elevated copy of the app. */
export const retryAsAdmin = (): Folder => invoke("retry_as_admin")
export const dismissReport = (): Folder => invoke("dismiss_report")

/** Follows what the app does to the open folder by itself, such as finding its icons. Gives a function that stops it. */
export function onFolderChanged(receive: (folder: FolderView) => void): () => void {
  const listening = listen<FolderView>("folder-changed", ({ payload }) => receive(payload))
  return () => void listening.then((stop) => stop())
}

/** The open folder's exes, starting with the one the icon comes from. Null when the folder was replaced. */
export const loadPatchChoices = (picker: number, icon: number) =>
  invoke<PatchChoices | null>("patch_choices", { picker, icon })
/** Looks at one of the open folder's exes. Null when the folder was replaced. */
export const inspectPatchableExe = (exe: number) => invoke<InspectedExe | null>("inspect_patchable_exe", { exe })
/** Gives one of the open folder's exes an icon. */
export const patchExe = (picker: number, icon: number, exe: number, keepsFullCopy: boolean): Folder =>
  invoke("patch_exe", { picker, icon, exe, keepsFullCopy })

/** The exes whose own icon was changed. */
export const loadPatchedApps = () => invoke<PatchedAppView[]>("patched_apps")
/** Restores an exe, or applies its icon again. Null when it is no longer listed. */
export const changePatchedApp = (id: string, change: PatchedAppChange) =>
  invoke<ExeReport | null>("change_patched_app", { id, change })
export const forgetPatchedApp = (id: string) => invoke<void>("forget_patched_app", { id })
export const openPatchedAppFolder = (id: string) => invoke<void>("open_patched_app_folder", { id })

/** Follows changes to the list of patched exes. Gives a function that stops it. */
export function onPatchedAppsChanged(reload: () => void): () => void {
  const listening = listen("patched-apps-changed", reload)
  return () => void listening.then((stop) => stop())
}

/** The folders rescanned often, and whether each is still there. */
export const loadLibraries = () => invoke<LibraryView[]>("libraries")
export const addLibrary = (folder: string) => invoke<void>("add_library", { folder })
export const removeLibrary = (folder: string) => invoke<void>("remove_library", { folder })

/** Sorts paths into a folder and icon files. */
export const sortPaths = (paths: string[]) => invoke<IconFileSelection>("sort_paths", { paths })

/** The folder and icon files among what was copied. */
export const readClipboard = () => invoke<IconFileSelection>("read_clipboard")

/** The picture of an icon, or of the open folder's own, `size` pixels wide. With a theme, on a plate if it would vanish in it. */
export const pictureAddress = (id: number, size: number, theme?: "light" | "dark") =>
  `http://thumbnail.localhost/${id}/${size}${theme ? `/${theme}` : ""}`
/** What to show an icon on, for a box of its own. */
export const loadBackdrops = (id: number) => invoke<Backdrops>("icon_backdrops", { id })

/** A built-in icon's picture, in a color of six hexadecimal digits. */
export const builtInPictureAddress = (id: string, style: BuiltInIconStyle, color: string, size: number) =>
  `http://thumbnail.localhost/built-in/${id}/${style}/${color}/${size}`

// Each of these gives the builder as it is afterwards.

export const loadBuilder = (place: BuilderPlace) => invoke<BuilderView>("builder", { place })
export const startIcon = (place: BuilderPlace) => invoke<BuilderView>("start_icon", { place })
/** Has new icons start with the look of the icon being built. */
export const setDefaultStyle = (place: BuilderPlace) => invoke<BuilderView>("set_default_style", { place })
/** Has new icons start with the app's own looks again. */
export const resetDefaultStyle = () => invoke<BuilderView>("reset_default_style")
export const changeBuilder = (place: BuilderPlace, change: BuilderChange) =>
  invoke<BuilderView>("change_builder", { place, change })
export const openBuilderFile = (place: BuilderPlace, file: string) =>
  invoke<BuilderView>("open_builder_file", { place, file })
export const browseForGlyph = (place: BuilderPlace, kindName: string) =>
  invoke<BuilderView>("browse_for_glyph", { place, kindName })
export const pickBuiltInIcon = (place: BuilderPlace, id: string, style: BuiltInIconStyle) =>
  invoke<BuilderView>("pick_built_in_icon", { place, id, style })
export const pickModuleIcon = (place: BuilderPlace, icon: number) =>
  invoke<BuilderView>("pick_module_icon", { place, icon })
export const leaveBuilderModule = (place: BuilderPlace) => invoke<BuilderView>("leave_builder_module", { place })
export const editSavedIcon = (id: string) => invoke<BuilderView>("edit_saved_icon", { id })

/** Opens a picker's icon in the folder's builder. Null when it can't be read, which the picker then says. */
export const customizeIcon = (picker: number) => invoke<BuilderView | null>("customize_icon", { picker })

/**
 * Every preview's pixels, the largest first, then what to show that one on (`readBackdrops`), for the look asked for. Empty
 * when it changed or draws nothing.
 */
export const drawPreviews = (place: BuilderPlace, look: number) =>
  invoke<ArrayBuffer>("draw_previews", { place, look })
/** The large preview's pixels, as the builder is now, then what to show it on. */
export const drawQuickPreview = (place: BuilderPlace) => invoke<ArrayBuffer>("draw_quick_preview", { place })

/** The built-in icons matching a search, the best first. */
export const findBuiltInIcons = (query: string, style: BuiltInIconStyle) =>
  invoke<BuiltInIconView[]>("find_built_in_icons", { query, style })

/** Picks the icon in the folder's builder. Null when it can't be drawn, which the builder then says. */
export const pickBuiltIcon = (picker: number, saves: boolean): Folder => invoke("use_built_icon", { picker, saves })
export const pickSavedIcon = (picker: number, id: string): Folder => invoke("use_saved_icon", { picker, id })

/** The saved icons, most recently used first. */
export const loadMyIcons = () => invoke<SavedIconView[]>("my_icons")
/** Saves the icon in My Icons' builder. Gives its ID, or null when it can't be drawn. */
export const saveIcon = () => invoke<string | null>("save_icon")
/** Gives the copy's ID. */
export const duplicateSavedIcon = (id: string, name: string) => invoke<string>("duplicate_saved_icon", { id, name })
export const renameSavedIcon = (id: string, name: string) => invoke<void>("rename_saved_icon", { id, name })
export const deleteSavedIcon = (id: string) => invoke<void>("delete_saved_icon", { id })
export const openSavedIconFolder = (id: string) => invoke<void>("open_saved_icon_folder", { id })
export const copySavedIcon = (id: string, part: CopiedPart) => invoke<void>("copy_saved_icon", { id, part })

/** Follows the folders and files launches ask for, this one's included. Gives a function that stops it. */
export function onPathRequested(open: (path: string) => void): () => void {
  const take = async () => {
    const path = await invoke<string | null>("take_requested_path")
    if (path !== null) open(path)
  }
  const listening = listen("path-requested", () => void take())
  // Once listening, so a path asked for in between isn't missed.
  void listening.then(take)
  return () => void listening.then((stop) => stop())
}

export type Point = { x: number; y: number }

type FileDragHandlers = {
  onEnter: (paths: string[]) => void
  /** Follows the pointer in the window, from the moment it enters. */
  onMove: (place: Point) => void
  onLeave: () => void
  onDrop: (paths: string[], place: Point) => void
}

/** Follows files dragged from Explorer over the window. Gives a function that stops it. */
export function onFileDrag({ onEnter, onMove, onLeave, onDrop }: FileDragHandlers): () => void {
  const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "leave") return onLeave()
    // Tauri counts in the screen's pixels.
    const place = {
      x: payload.position.x / window.devicePixelRatio,
      y: payload.position.y / window.devicePixelRatio,
    }
    if (payload.type === "drop") return onDrop(payload.paths, place)
    if (payload.type === "enter") onEnter(payload.paths)
    onMove(place)
  })
  return () => void listening.then((stop) => stop())
}
