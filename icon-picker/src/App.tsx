import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react"
import { AppWindow, Palette } from "lucide-react"
import {
  addIconFiles,
  addLibrary,
  chooseFolder,
  isFolder,
  loadSettings,
  onFileDrag,
  onFolderChanged,
  onFolderRequested,
  openFolder,
  openLibraries,
  readClipboard,
  saveIconTarget,
  savePickerPanelWidth,
  saveSingleColumnWidth,
  saveTheme,
  searchDeep,
  selectRow,
  showWindow,
  sortPaths,
  switchMode,
  type Point,
} from "./api"
import { AppTitleBar, TITLE_BAR_HEIGHT } from "./AppTitleBar"
import type { BatchDropTarget } from "./BatchView"
import type { DataMoveReport } from "./bindings/DataMoveReport"
import type { FolderView } from "./bindings/FolderView"
import type { IconFileSelection } from "./bindings/IconFileSelection"
import type { OpenMode } from "./bindings/OpenMode"
import type { SettingsView } from "./bindings/SettingsView"
import { Dialog, type DialogContent } from "./Dialog"
import { noteError, watchErrors } from "./errors"
import { FileDragOverlay, Notice } from "./FileDragOverlay"
import { actionFor, titleOf, type FileAction, type FilePlace } from "./files"
import { FolderPage } from "./FolderPage"
import { HomePage } from "./HomePage"
import { goBack, goTo, goToNewFolder, startAt, type Page } from "./navigation"
import { PlaceholderPage } from "./PlaceholderPage"
import { SettingsPage } from "./SettingsPage"
import { strings } from "./strings"
import { useDialogs } from "./useDialogs"

/** Windows' key code for V, the same wherever the layout puts the letter. */
const V_KEY = 86
const NOTICE_MILLISECONDS = 4000

/** Where files would go, and the picker that would take them. */
type FileTarget = { place: FilePlace; picker: number | null }
const ELSEWHERE: FileTarget = { place: "elsewhere", picker: null }

/** What the app knows before it draws anything. */
export type Start = { settings: SettingsView; folder: FolderView | null; dataMove: DataMoveReport | null }

function failedMove({ dataMove, settings }: Start): DialogContent[] {
  if (dataMove === null || dataMove.result === "moved") return []
  const { title, body, timedOut } = strings.notMovedDialog
  return [{ title, body: body(dataMove.result === "failed" ? dataMove.message : timedOut, settings.dataFolder) }]
}

export function App({ start }: { start: Start }) {
  const [settings, setSettings] = useState(start.settings)
  // A page loaded again keeps its folder's tab.
  const [folder, setFolder] = useState(start.folder)
  // The restart that moves the data was asked for in Settings, so it comes back there.
  const [navigation, setNavigation] = useState(startAt(start.dataMove === null ? "home" : "settings"))
  const [dragged, setDragged] = useState<IconFileSelection | null>(null)
  const [draggedOver, setDraggedOver] = useState(ELSEWHERE)
  const [notice, setNotice] = useState<string | null>(null)
  const [isOpening, setIsOpening] = useState(false)
  const { current: dialog, ask, close: closeDialog } = useDialogs(failedMove(start))
  const { page } = navigation

  useEffect(() => void showWindow(), [])

  useEffect(
    () =>
      watchErrors((error) => {
        void noteError(error).then((body) => ask({ title: strings.errorDialog.title, body }))
      }),
    [ask],
  )

  useEffect(() => {
    document.documentElement.dataset.theme = settings.theme
  }, [settings.theme])

  useEffect(() => {
    if (notice === null) return
    const timer = setTimeout(() => setNotice(null), NOTICE_MILLISECONDS)
    return () => clearTimeout(timer)
  }, [notice])

  /** Shows a changed setting at once and saves it, going back to the saved ones when that fails. */
  const change = async (changed: Partial<SettingsView>, saving: Promise<void>) => {
    setSettings((settings) => ({ ...settings, ...changed }))
    try {
      await saving
    } catch (error) {
      setSettings(await loadSettings())
      throw error
    }
  }

  // The folder as last heard of, for work that outlives a drawing. Answers and news can cross on their way.
  const latest = useRef(start.folder)
  const receive = useCallback((folder: FolderView | null) => {
    if (folder === null || folder.version <= (latest.current?.version ?? 0)) return
    latest.current = folder
    setFolder(folder)
  }, [])
  const receiveFrom = useCallback(async (folder: Promise<FolderView | null>) => receive(await folder), [receive])
  useEffect(() => onFolderChanged(receive), [receive])

  // One at a time: each is about the folder the one before left open.
  const working = useRef(Promise.resolve())
  const inTurn = useCallback((work: () => Promise<void>) => {
    const turn = working.current.then(async () => {
      setNotice(null)
      await work()
    })
    working.current = turn.catch(() => {})
    return turn
  }, [])

  /** Gives whether to go on, once what was done by hand in the open folder is applied or let go. */
  const canLeave = useCallback(
    async (body: (folder: string) => string) => {
      const open = latest.current
      if (!open?.hasUnappliedChanges) return true
      const { title, confirm } = strings.discardDialog
      return ask({ title, body: body(titleOf(open.folders)), confirm, isDestructive: true })
    },
    [ask],
  )

  /** Shows what `load` opens in place of the open folder, or says that `path` isn't there when that is nothing. */
  const replaceFolder = useCallback(
    async (path: string, load: () => Promise<FolderView | null>) => {
      const isThere = await isFolder(path)
      if (isThere && !(await canLeave(strings.discardDialog.replacing))) return
      const folder = isThere ? await load() : null
      if (folder) {
        receive(folder)
        setNavigation(goToNewFolder)
      } else {
        const { title, body } = strings.folderNotFoundDialog
        void ask({ title, body: body(path) })
      }
    },
    [ask, canLeave, receive],
  )

  const open = useCallback(
    (path: string) => inTurn(() => replaceFolder(path, () => openFolder(path))),
    [inTurn, replaceFolder],
  )
  const rescan = (libraries: string[]) => inTurn(() => replaceFolder(libraries[0], () => openLibraries(libraries)))

  useEffect(() => onFolderRequested((path) => void open(path)), [open])

  const changeMode = (mode: OpenMode) =>
    inTurn(async () => {
      if (await canLeave(() => strings.discardDialog.switching)) await receiveFrom(switchMode(mode))
    })

  const changeDepth = (isDeep: boolean) =>
    inTurn(async () => {
      if (await canLeave(() => strings.discardDialog.switching)) await receiveFrom(searchDeep(isDeep))
    })

  /** Where files dropped at a point of the window go. A folder whose mode isn't known yet takes none. */
  const targetAt = ({ x, y }: Point): FileTarget => {
    if (page !== "folder" || (!folder?.single && !folder?.batch)) return ELSEWHERE
    if (y < TITLE_BAR_HEIGHT) return { place: "titleBar", picker: null }
    if (folder.single) return { place: "single", picker: folder.single.picker.id }
    const element = document.elementFromPoint(x, y)
    const row = element?.closest<HTMLElement>("[data-row]")?.dataset.row
    if (row !== undefined) return { place: "row", picker: Number(row) }
    const panel = element?.closest<HTMLElement>("[data-picker-panel]")?.dataset.pickerPanel
    return panel === undefined ? { place: "batch", picker: null } : { place: "panel", picker: Number(panel) }
  }

  /** Where pasted files go: in Batch, to the selected row. */
  const targetOfPaste = (): FileTarget => {
    if (page !== "folder") return ELSEWHERE
    if (folder?.single) return { place: "single", picker: folder.single.picker.id }
    if (!folder?.batch) return ELSEWHERE
    const { selected } = folder.batch
    return selected ? { place: "panel", picker: selected.id } : { place: "nothingSelected", picker: null }
  }

  const take = async (files: IconFileSelection, { place, picker }: FileTarget) => {
    const action = actionFor(files, place)
    if (action === "openFolder") {
      await open(files.folder!)
    } else if (action === "useAsIcon") {
      await inTurn(async () => {
        setIsOpening(true)
        try {
          // The row's icons show what was added.
          if (place === "row") await receiveFrom(selectRow(picker!))
          await receiveFrom(addIconFiles(picker!, files.iconFiles))
        } finally {
          setIsOpening(false)
        }
      })
    } else {
      setNotice(strings.files[action])
    }
  }

  // Counts drags, so one that ended before its files were sorted doesn't show.
  const drag = useRef(0)
  const endDrag = () => {
    drag.current += 1
    setDragged(null)
  }
  const onDragEnter = useEffectEvent(async (paths: string[]) => {
    if (dialog) return
    endDrag()
    const current = drag.current
    const files = await sortPaths(paths)
    if (drag.current === current) setDragged(files)
  })
  const onDragLeave = useEffectEvent(endDrag)
  const onDragMove = useEffectEvent((point: Point) => {
    const { place, picker } = targetAt(point)
    setDraggedOver((target) => (target.place === place && target.picker === picker ? target : { place, picker }))
  })
  const onDrop = useEffectEvent(async (paths: string[], point: Point) => {
    endDrag()
    // Before the files are sorted: the rows can move meanwhile.
    const target = targetAt(point)
    if (!dialog) await take(await sortPaths(paths), target)
  })
  useEffect(
    () =>
      onFileDrag({
        onEnter: (paths) => void onDragEnter(paths),
        onMove: (point) => onDragMove(point),
        onLeave: () => onDragLeave(),
        onDrop: (paths, point) => void onDrop(paths, point),
      }),
    [],
  )

  const onKeyDown = useEffectEvent(async (event: KeyboardEvent) => {
    const isPaste = event.ctrlKey && !event.altKey && !event.shiftKey && event.keyCode === V_KEY
    const isInTextBox = event.target instanceof HTMLInputElement && event.target.type !== "checkbox"
    if (!isPaste || event.repeat || isInTextBox || dialog) return
    event.preventDefault()
    const target = targetOfPaste()
    await take(await readClipboard(), target)
  })
  useEffect(() => {
    const listener = (event: KeyboardEvent) => void onKeyDown(event)
    window.addEventListener("keydown", listener)
    return () => window.removeEventListener("keydown", listener)
  }, [])

  const choose = async () => {
    const path = await chooseFolder()
    if (path !== null) await open(path)
  }

  const addChosenLibrary = async () => {
    const path = await chooseFolder()
    if (path !== null) await addLibrary(path)
  }

  const changeTheme = (theme: SettingsView["theme"]) => void change({ theme }, saveTheme(theme))
  const dragAction: FileAction = dragged && !dialog ? actionFor(dragged, draggedOver.place) : "none"
  // A part of Batch shows it takes the files by itself.
  const isOverPart = dragAction === "useAsIcon" && draggedOver.place !== "single"
  const dropTarget: BatchDropTarget = !isOverPart
    ? null
    : draggedOver.place === "panel"
      ? "panel"
      : { row: draggedOver.picker! }

  const pages: Record<Page, () => React.ReactNode> = {
    home: () => <HomePage onChooseFolder={choose} onRescan={(libraries) => void rescan(libraries)} />,
    myIcons: () => (
      <PlaceholderPage icon={Palette} title={strings.navigation.myIcons} text={strings.notBuilt.myIcons} />
    ),
    patchedApps: () => (
      <PlaceholderPage icon={AppWindow} title={strings.navigation.patchedApps} text={strings.notBuilt.patchedApps} />
    ),
    folder: () =>
      folder && (
        <FolderPage
          folder={folder}
          dropTarget={dropTarget}
          columnWidth={settings.singleColumnWidth}
          onColumnWidthChange={(singleColumnWidth) =>
            void change({ singleColumnWidth }, saveSingleColumnWidth(singleColumnWidth))
          }
          panelWidth={settings.pickerPanelWidth}
          onPanelWidthChange={(pickerPanelWidth) =>
            void change({ pickerPanelWidth }, savePickerPanelWidth(pickerPanelWidth))
          }
          onChangeFolder={() => void choose()}
          onSwitchMode={(mode) => void changeMode(mode)}
          onSearchDeep={(isDeep) => void changeDepth(isDeep)}
          ask={ask}
          onChange={receiveFrom}
        />
      ),
    settings: () => (
      <SettingsPage
        settings={settings}
        onThemeChange={changeTheme}
        onIconTargetChange={(iconTarget) => void change({ iconTarget }, saveIconTarget(iconTarget))}
        onAddLibrary={addChosenLibrary}
        ask={ask}
      />
    ),
  }

  return (
    <div className="relative flex h-full flex-col">
      <AppTitleBar
        page={page}
        folders={folder?.folders ?? null}
        canGoBack={navigation.previous.length > 0}
        theme={settings.theme}
        isInert={dialog !== undefined}
        onBack={() => setNavigation(goBack)}
        onNavigate={(next) => setNavigation((navigation) => goTo(navigation, next))}
        onThemeChange={changeTheme}
      />
      <main
        inert={dialog !== undefined}
        className="min-h-0 flex-1 overflow-hidden rounded-tl-[10px] border-t border-l border-line bg-layer"
      >
        {pages[page]()}
      </main>
      {dragAction !== "none" && !isOverPart ? (
        <FileDragOverlay action={dragAction} />
      ) : isOpening ? (
        <Notice text={strings.files.opening} />
      ) : (
        notice && <Notice text={notice} />
      )}
      {dialog && <Dialog content={dialog} onClose={closeDialog} />}
    </div>
  )
}
