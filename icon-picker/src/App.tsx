import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react"
import { AppWindow, Palette } from "lucide-react"
import {
  addIconFiles,
  chooseFolder,
  isFolder,
  loadSettings,
  onFileDrag,
  onFolderChanged,
  onFolderRequested,
  openFolder,
  readClipboard,
  saveIconTarget,
  saveSingleColumnWidth,
  saveTheme,
  showWindow,
  sortPaths,
  switchMode,
} from "./api"
import { AppTitleBar, TITLE_BAR_HEIGHT } from "./AppTitleBar"
import type { DataMoveReport } from "./bindings/DataMoveReport"
import type { FolderView } from "./bindings/FolderView"
import type { IconFileSelection } from "./bindings/IconFileSelection"
import type { OpenMode } from "./bindings/OpenMode"
import type { SettingsView } from "./bindings/SettingsView"
import { Dialog, type DialogContent } from "./Dialog"
import { noteError, watchErrors } from "./errors"
import { FileDragOverlay, Notice } from "./FileDragOverlay"
import { actionFor, type FileAction, type FilePlace } from "./files"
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
  const [isOverTitleBar, setIsOverTitleBar] = useState(false)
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
  const receiveFrom = useCallback(
    async (folder: Promise<FolderView | null>) => receive(await folder),
    [receive],
  )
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

  /** Gives whether to go on, once the icon picked in the open folder is applied or let go. */
  const canLeave = useCallback(
    async (body: (folder: string) => string) => {
      const open = latest.current
      if (!open?.hasUnappliedPick) return true
      const { title, confirm } = strings.discardDialog
      return ask({ title, body: body(open.folder), confirm, isDestructive: true })
    },
    [ask],
  )

  const open = useCallback(
    (path: string) =>
      inTurn(async () => {
        const isThere = await isFolder(path)
        if (isThere && !(await canLeave(strings.discardDialog.replacing))) return
        const folder = isThere ? await openFolder(path) : null
        if (folder) {
          receive(folder)
          setNavigation(goToNewFolder)
        } else {
          const { title, body } = strings.folderNotFoundDialog
          void ask({ title, body: body(path) })
        }
      }),
    [ask, canLeave, inTurn, receive],
  )

  useEffect(() => onFolderRequested((path) => void open(path)), [open])

  const changeMode = (mode: OpenMode) =>
    inTurn(async () => {
      if (await canLeave(() => strings.discardDialog.switching)) await receiveFrom(switchMode(mode))
    })

  // A folder whose mode isn't known yet takes nothing, like Batch.
  const folderPlace: FilePlace = folder?.single ? "single" : folder?.mode === "batch" ? "batch" : "elsewhere"
  const place = page === "folder" ? folderPlace : "elsewhere"
  const placeOfDrop = (isOverTitleBar: boolean) => (isOverTitleBar && place !== "elsewhere" ? "titleBar" : place)

  const take = async (files: IconFileSelection, place: FilePlace) => {
    const action = actionFor(files, place)
    if (action === "openFolder") {
      await open(files.folder!)
    } else if (action === "useAsIcon") {
      const { picker } = folder!.single!
      await inTurn(async () => {
        setIsOpening(true)
        try {
          await receiveFrom(addIconFiles(picker.id, files.iconFiles))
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
  const onDrop = useEffectEvent(async (paths: string[], y: number) => {
    endDrag()
    if (!dialog) await take(await sortPaths(paths), placeOfDrop(y < TITLE_BAR_HEIGHT))
  })
  useEffect(
    () =>
      onFileDrag({
        onEnter: (paths) => void onDragEnter(paths),
        onMove: (y) => setIsOverTitleBar(y < TITLE_BAR_HEIGHT),
        onLeave: () => onDragLeave(),
        onDrop: (paths, y) => void onDrop(paths, y),
      }),
    [],
  )

  const onKeyDown = useEffectEvent(async (event: KeyboardEvent) => {
    const isPaste = event.ctrlKey && !event.altKey && !event.shiftKey && event.keyCode === V_KEY
    const isInTextBox = event.target instanceof HTMLInputElement && event.target.type !== "checkbox"
    if (!isPaste || event.repeat || isInTextBox || dialog) return
    event.preventDefault()
    await take(await readClipboard(), place)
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

  const changeTheme = (theme: SettingsView["theme"]) => void change({ theme }, saveTheme(theme))
  const dragAction: FileAction = dragged && !dialog ? actionFor(dragged, placeOfDrop(isOverTitleBar)) : "none"

  const pages: Record<Page, () => React.ReactNode> = {
    home: () => <HomePage onChooseFolder={choose} />,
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
          columnWidth={settings.singleColumnWidth}
          onColumnWidthChange={(singleColumnWidth) =>
            void change({ singleColumnWidth }, saveSingleColumnWidth(singleColumnWidth))
          }
          onChangeFolder={() => void choose()}
          onSwitchMode={(mode) => void changeMode(mode)}
          onChange={receiveFrom}
        />
      ),
    settings: () => (
      <SettingsPage
        settings={settings}
        onThemeChange={changeTheme}
        onIconTargetChange={(iconTarget) => void change({ iconTarget }, saveIconTarget(iconTarget))}
        ask={ask}
      />
    ),
  }

  return (
    <div className="relative flex h-full flex-col">
      <AppTitleBar
        page={page}
        folder={folder?.folder ?? null}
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
      {dragAction !== "none" ? (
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
