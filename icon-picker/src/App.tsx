import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react"
import { AppWindow, Palette } from "lucide-react"
import {
  addIconFiles,
  chooseFolder,
  loadSettings,
  onFileDrag,
  onFolderRequested,
  openFolder,
  readClipboard,
  saveIconTarget,
  saveTheme,
  showWindow,
  sortPaths,
} from "./api"
import { AppTitleBar } from "./AppTitleBar"
import type { DataMoveReport } from "./bindings/DataMoveReport"
import type { IconFileSelection } from "./bindings/IconFileSelection"
import type { SessionView } from "./bindings/SessionView"
import type { SettingsView } from "./bindings/SettingsView"
import { Dialog, type DialogContent } from "./Dialog"
import { noteError, watchErrors } from "./errors"
import { FileDragOverlay, Notice } from "./FileDragOverlay"
import { actionFor, type FileAction } from "./files"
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
export type Start = { settings: SettingsView; view: SessionView; dataMove: DataMoveReport | null }

type OpenedFolder = { view: SessionView; selected: number | null }

const opened = (view: SessionView): OpenedFolder => ({ view, selected: view.candidates.length > 0 ? 0 : null })

function failedMove({ dataMove, settings }: Start): DialogContent[] {
  if (dataMove === null || dataMove.result === "moved") return []
  const { title, body, timedOut } = strings.notMovedDialog
  return [{ title, body: body(dataMove.result === "failed" ? dataMove.message : timedOut, settings.dataFolder) }]
}

export function App({ start }: { start: Start }) {
  const [settings, setSettings] = useState(start.settings)
  // A page loaded again keeps its folder's tab.
  const [folder, setFolder] = useState(start.view.folder === null ? null : opened(start.view))
  // The restart that moves the data was asked for in Settings, so it comes back there.
  const [navigation, setNavigation] = useState(startAt(start.dataMove === null ? "home" : "settings"))
  const [dragged, setDragged] = useState<IconFileSelection | null>(null)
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

  // One at a time: the app holds one open folder, and the page has to show that one.
  const opening = useRef(Promise.resolve())
  const inTurn = useCallback((work: () => Promise<void>) => {
    const turn = opening.current.then(async () => {
      setNotice(null)
      setIsOpening(true)
      try {
        await work()
      } finally {
        setIsOpening(false)
      }
    })
    opening.current = turn.catch(() => {})
    return turn
  }, [])

  const open = useCallback(
    (path: string) =>
      inTurn(async () => {
        const view = await openFolder(path)
        if (view) {
          setFolder(opened(view))
          setNavigation(goToNewFolder)
        } else {
          const { title, body } = strings.folderNotFoundDialog
          void ask({ title, body: body(path) })
        }
      }),
    [ask, inTurn],
  )

  useEffect(() => onFolderRequested((path) => void open(path)), [open])

  const take = async (files: IconFileSelection) => {
    const action = actionFor(files, page)
    if (action === "openFolder") {
      await open(files.folder!)
    } else if (action === "useAsIcon") {
      await inTurn(async () => {
        const view = await addIconFiles(files.iconFiles)
        if (view) setFolder(opened(view))
        else setNotice(strings.files.noIcon)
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
  const onDrop = useEffectEvent(async (paths: string[]) => {
    endDrag()
    if (!dialog) await take(await sortPaths(paths))
  })
  useEffect(
    () =>
      onFileDrag({
        onEnter: (paths) => void onDragEnter(paths),
        onLeave: () => onDragLeave(),
        onDrop: (paths) => void onDrop(paths),
      }),
    [],
  )

  const onKeyDown = useEffectEvent(async (event: KeyboardEvent) => {
    const isPaste = event.ctrlKey && !event.altKey && !event.shiftKey && event.keyCode === V_KEY
    const isInTextBox = event.target instanceof HTMLInputElement && event.target.type !== "checkbox"
    if (!isPaste || event.repeat || isInTextBox || dialog) return
    event.preventDefault()
    await take(await readClipboard())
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
  const dragAction: FileAction = dragged && !dialog ? actionFor(dragged, page) : "none"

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
          key={folder.view.generation}
          {...folder}
          onSelect={(selected) => setFolder({ ...folder, selected })}
          onViewChange={(view) => setFolder((folder) => folder && { ...folder, view })}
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
        folder={folder?.view.folder ?? null}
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
