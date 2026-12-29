import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react"
import {
  TitleBarUpdateButton,
  WhatsNewFallbackToast,
  WhatsNewModal,
  useToast,
} from "@fuzen/ui/react"
import { useFuzenUpdater } from "@fuzen/ui/tauri/react"
import appIcon from "../src-tauri/icons/icon.png"
import {
  addIconFiles,
  addLibrary,
  chooseFolder,
  customizeIcon,
  isFolder,
  loadSettings,
  moveData,
  onFileDrag,
  onFolderChanged,
  openDataFolder,
  onPathRequested,
  openFolder,
  openLibraries,
  openWebPage,
  pickBuiltIcon,
  pickSavedIcon,
  readClipboard,
  saveIconTarget,
  saveMyIconsListWidth,
  savePickerPanelWidth,
  saveRightClickEntry,
  saveShowsWhatsNew,
  saveSingleColumnWidth,
  saveTheme,
  saveUpdateMode,
  searchDeep,
  seeWhatsNew,
  selectRow,
  setUnsavedWork,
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
import { changesSince } from "./changelog"
import type { DialogContent } from "./Dialog"
import { messageOf, noteError, watchErrors } from "./errors"
import { FileDragOverlay, Notice } from "./FileDragOverlay"
import { actionFor, titleOf, type FileAction, type FilePlace } from "./files"
import { FolderPage } from "./FolderPage"
import { HomePage } from "./HomePage"
import { IconBuilderDialog } from "./IconBuilderDialog"
import type { BuildStart } from "./IconPickerPanel"
import { MyIconsPage } from "./MyIconsPage"
import { goBack, goTo, goToNewFolder, startAt, type Navigation, type Page } from "./navigation"
import { PatchedAppsPage } from "./PatchedAppsPage"
import { SettingsPage } from "./SettingsPage"
import { strings } from "./strings"
import { useBuilder } from "./useBuilder"
import { useDialogs } from "./useDialogs"
import { useMyIcons } from "./useMyIcons"
import { usePatchedApps } from "./usePatchedApps"
import { WhatsNew, type WhatsNewView } from "./WhatsNew"

/** Windows' key code for V, the same wherever the layout puts the letter. */
const V_KEY = 86
const REPOSITORY = "https://github.com/Fuzen777/IconPicker"

/** Where files would go, and the picker that would take them. */
type FileTarget = { place: FilePlace; picker: number | null }
/** The inputs that take no text. */
const TEXTLESS_INPUTS = ["checkbox", "range", "color"]
const ELSEWHERE: FileTarget = { place: "elsewhere", picker: null }

/** The builder open over a folder, for one of its pickers. */
type Building = { picker: number; pane: "list" | "builder"; opener: Element | null }

/** What the app knows before it draws anything. */
export type Start = { settings: SettingsView; folder: FolderView | null; dataMove: DataMoveReport | null }

function failedMove({ dataMove, settings }: Start): DialogContent[] {
  if (dataMove === null || dataMove.result === "moved") return []
  const { title, body, timedOut } = strings.notMovedDialog
  return [{ title, body: body(dataMove.result === "failed" ? dataMove.message : timedOut, settings.dataFolder) }]
}

export function App({ start }: { start: Start }) {
  const toast = useToast()
  const [settings, setSettings] = useState(start.settings)
  const settingsRef = useRef(settings)
  useEffect(() => {
    settingsRef.current = settings
  }, [settings])
  // A page loaded again keeps its folder's tab.
  const [folder, setFolder] = useState(start.folder)
  // The restart that moves the data was asked for in Settings, so it comes back there.
  const [navigation, setNavigation] = useState(startAt(start.dataMove === null ? "home" : "settings"))
  const [dragged, setDragged] = useState<IconFileSelection | null>(null)
  const [draggedOver, setDraggedOver] = useState(ELSEWHERE)
  const [dataMoveError, setDataMoveError] = useState<string | null>(null)
  const [isOpening, setIsOpening] = useState(false)
  const { dialog, show, ask, askForText } = useDialogs(failedMove(start))
  const { page } = navigation
  const myIcons = useMyIcons({ ask, askForText })
  const patchedApps = usePatchedApps({ ask })
  const folderBuilder = useBuilder("folder")
  const [building, setBuilding] = useState<Building | null>(null)
  const hasUnseenChanges = changesSince(settings.updatedFrom, settings.version).length > 0
  const hasUnseenChangesRef = useRef(hasUnseenChanges)
  useEffect(() => {
    hasUnseenChangesRef.current = hasUnseenChanges
  }, [hasUnseenChanges])
  const [whatsNew, setWhatsNew] = useState<WhatsNewView | null>(null)
  const checkedAutoWhatsNewRef = useRef(false)
  const [isToastDismissed, setIsToastDismissed] = useState(false)
  /** Files can't be dropped or pasted. */
  const isBlocked = dialog !== undefined || whatsNew !== null
  const isCovered = isBlocked || building !== null

  const hasUnsavedWork = Boolean(folder?.hasUnappliedChanges || myIcons.isDirty || building !== null)
  useEffect(() => {
    void setUnsavedWork(hasUnsavedWork)
  }, [hasUnsavedWork])

  /** Shows a changed setting at once and saves it, going back to the saved ones when that fails. */
  const change = useCallback(async (changed: Partial<SettingsView>, saving: Promise<void>) => {
    setSettings((current) => ({ ...current, ...changed }))
    try {
      await saving
    } catch (error) {
      setSettings(await loadSettings())
      throw error
    }
  }, [])

  const updater = useFuzenUpdater({
    onReadyToast: (item) => toast.show(item),
    onResultToast: (item, result) => {
      if (result.outcome === "updated" && settingsRef.current.showsWhatsNew && hasUnseenChangesRef.current) {
        return
      }
      toast.show(item)
    },
    onOpenWhatsNew: () => setWhatsNew(hasUnseenChangesRef.current ? "changes" : "history"),
    onPersistMode: async (mode) => {
      await change({ updateMode: mode }, saveUpdateMode(mode))
    },
  })

  useEffect(() => {
    if (checkedAutoWhatsNewRef.current) return
    if (!hasUnseenChanges || !settings.showsWhatsNew) return
    checkedAutoWhatsNewRef.current = true
    if (updater.shouldDeferWhatsNew && !document.hasFocus()) {
      const onFocus = () => {
        window.removeEventListener("focus", onFocus)
        setWhatsNew("changes")
      }
      window.addEventListener("focus", onFocus)
      return () => window.removeEventListener("focus", onFocus)
    }
    queueMicrotask(() => setWhatsNew("changes"))
  }, [hasUnseenChanges, settings.showsWhatsNew, updater.shouldDeferWhatsNew])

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

  const seeChanges = useCallback(async () => {
    await seeWhatsNew()
    setSettings((settings) => ({ ...settings, updatedFrom: null }))
  }, [])
  // A version with nothing to tell counts as seen.
  const hasNothingToTell = settings.updatedFrom !== null && !hasUnseenChanges
  useEffect(() => {
    if (hasNothingToTell) void seeWhatsNew()
  }, [hasNothingToTell])
  const closeWhatsNew = useCallback(() => {
    setWhatsNew(null)
    if (hasUnseenChanges) void seeChanges()
  }, [hasUnseenChanges, seeChanges])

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

  /** Whether the page can be left: My Icons asks about an icon that isn't saved. */
  const canLeavePage = async () => page !== "myIcons" || (await myIcons.canDiscard())
  // As last drawn, for a folder that opens from outside.
  const latestCanLeavePage = useRef(canLeavePage)
  useEffect(() => {
    latestCanLeavePage.current = canLeavePage
  })
  const navigate = async (move: (navigation: Navigation) => Navigation) => {
    if (move(navigation).page !== page && (await canLeavePage())) setNavigation(move)
  }

  /** Shows what `load` opens in place of the open folder, or says that `path` isn't there when that is nothing. */
  const replaceFolder = useCallback(
    async (path: string, load: () => Promise<FolderView | null>) => {
      const isThere = await isFolder(path)
      if (isThere) {
        const canReplace = (await latestCanLeavePage.current()) && (await canLeave(strings.discardDialog.replacing))
        if (!canReplace) return
      }
      const folder = isThere ? await load() : null
      if (folder) {
        receive(folder)
        setNavigation(goToNewFolder)
        setBuilding(null)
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

  /** Starts a new icon on a file, in My Icons. */
  const startIcon = async (file: string) => {
    if (page === "myIcons") return myIcons.startFrom(file)
    if (building) {
      const { title, body, confirm } = strings.myIcons.discardDialog
      const isDirty = building.pane === "builder" && folderBuilder.view?.isDirty
      if (isDirty && !(await ask({ title, body, confirm, isDestructive: true }))) return
      setBuilding(null)
    }
    myIcons.startOnVisit(file)
    setNavigation((navigation) => goTo(navigation, "myIcons"))
  }

  /** Opens what a launch asked for: a folder, or a file to make an icon from. */
  const openRequested = useEffectEvent(async (path: string) => {
    const { folder, iconFiles } = await sortPaths([path])
    if (folder === null && iconFiles.length > 0) await startIcon(iconFiles[0])
    else await open(path)
  })
  useEffect(() => onPathRequested((path) => void openRequested(path)), [])

  const changeMode = (mode: OpenMode) =>
    inTurn(async () => {
      if (await canLeave(() => strings.discardDialog.switching)) await receiveFrom(switchMode(mode))
    })

  const changeDepth = (isDeep: boolean) =>
    inTurn(async () => {
      if (await canLeave(() => strings.discardDialog.switching)) await receiveFrom(searchDeep(isDeep))
    })

  /** Opens the builder over a folder, for one of its pickers. */
  const build = async (picker: number, start: BuildStart) => {
    const opener = document.activeElement
    if (start === "icons") {
      await folderBuilder.start()
    } else {
      const view = start === "customize" ? await customizeIcon(picker) : start
      if (view === null) return
      await folderBuilder.show(async () => view)
    }
    setBuilding({ picker, pane: start === "icons" ? "list" : "builder", opener })
  }
  const showBuilder = () => setBuilding((building) => building && { ...building, pane: "builder" })
  const closeBuilder = () => setBuilding(null)
  const opener = building?.opener
  useEffect(() => {
    if (!(opener instanceof HTMLElement)) return
    return () => opener.focus()
  }, [opener])

  /** Where files dropped at a point of the window go. A folder whose mode isn't known yet takes none. */
  const targetAt = ({ x, y }: Point): FileTarget => {
    if (building) return { place: "builderDialog", picker: null }
    if (page === "myIcons") {
      if (y < TITLE_BAR_HEIGHT) return { place: "titleBar", picker: null }
      const isOverList = document.elementFromPoint(x, y)?.closest("[data-saved-icons]")
      return { place: isOverList ? "savedIcons" : "builder", picker: null }
    }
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
    if (building) return { place: "builderDialog", picker: null }
    if (page === "myIcons") return { place: "builder", picker: null }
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
    } else if (action === "startIcon") {
      await myIcons.startFrom(files.iconFiles[0])
    } else if (action === "useAsIcon") {
      await inTurn(async () => {
        setIsOpening(true)
        try {
          // The builder has one glyph.
          if (place === "builder") return await myIcons.builder.openFile(files.iconFiles[0])
          if (place === "builderDialog") {
            await folderBuilder.openFile(files.iconFiles[0])
            return showBuilder()
          }
          // The row's icons show what was added.
          if (place === "row") await receiveFrom(selectRow(picker!))
          await receiveFrom(addIconFiles(picker!, files.iconFiles))
        } finally {
          setIsOpening(false)
        }
      })
    } else {
      toast.show({ tone: "info", title: strings.files[action] })
    }
  }

  // Counts drags, so one that ended before its files were sorted doesn't show.
  const drag = useRef(0)
  const endDrag = () => {
    drag.current += 1
    setDragged(null)
  }
  const onDragEnter = useEffectEvent(async (paths: string[]) => {
    if (isBlocked) return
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
    if (!isBlocked) await take(await sortPaths(paths), target)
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
    const isInTextBox = event.target instanceof HTMLInputElement && !TEXTLESS_INPUTS.includes(event.target.type)
    if (!isPaste || event.repeat || isInTextBox || isBlocked) return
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
  const changeRightClickEntry = async (isOn: boolean) => {
    const rightClickEntry = await saveRightClickEntry(isOn)
    setSettings((settings) => ({ ...settings, rightClickEntry }))
  }
  const confirmAndApplyUpdate = async () => {
    if (!(await canLeavePage())) return
    if (!(await canLeave(() => strings.discardDialog.switching))) return
    await updater.apply()
  }
  const handleMoveData = async (toLocal: boolean) => {
    setDataMoveError(null)
    if (!(await canLeavePage())) return
    if (!(await canLeave(() => strings.discardDialog.switching))) return
    try {
      await moveData(toLocal)
    } catch (error) {
      setDataMoveError(messageOf(error))
    }
  }
  const dragAction: FileAction = dragged && !isBlocked ? actionFor(dragged, draggedOver.place) : "none"
  // A part of a page shows it takes the files by itself.
  const isOverPart = (dragAction === "useAsIcon" && draggedOver.place !== "single") || dragAction === "startIcon"
  const draggedPlace = isOverPart ? draggedOver.place : null
  const dropTarget: BatchDropTarget =
    draggedPlace === "panel" ? "panel" : draggedPlace === "row" ? { row: draggedOver.picker! } : null

  const pages: Record<Page, () => React.ReactNode> = {
    home: () => <HomePage onChooseFolder={choose} onRescan={(libraries) => void rescan(libraries)} />,
    myIcons: () => (
      <MyIconsPage
        myIcons={myIcons}
        dropTarget={draggedPlace === "savedIcons" || draggedPlace === "builder" ? draggedPlace : null}
        listWidth={settings.myIconsListWidth}
        onListWidthChange={(myIconsListWidth) =>
          void change({ myIconsListWidth }, saveMyIconsListWidth(myIconsListWidth))
        }
      />
    ),
    patchedApps: () => <PatchedAppsPage patchedApps={patchedApps} ask={ask} />,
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
          show={show}
          onChange={receiveFrom}
          onBuild={build}
        />
      ),
    settings: () => (
      <SettingsPage
        settings={settings}
        onThemeChange={changeTheme}
        onIconTargetChange={(iconTarget) => void change({ iconTarget }, saveIconTarget(iconTarget))}
        onRightClickEntryChange={(isOn) => void changeRightClickEntry(isOn)}
        onShowsWhatsNewChange={(showsWhatsNew) => void change({ showsWhatsNew }, saveShowsWhatsNew(showsWhatsNew))}
        onAddLibrary={addChosenLibrary}
        ask={ask}
        hasUnseenChanges={hasUnseenChanges}
        onShowWhatsNew={() => setWhatsNew(hasUnseenChanges ? "changes" : "history")}
        onOpenDataFolder={() => void openDataFolder()}
        onMoveData={handleMoveData}
        dataMoveError={dataMoveError}
        updater={
          updater.snapshot && !settings.isDev
            ? {
                snapshot: updater.snapshot,
                idleActivityDetail: "unsaved icons or picks",
                onCheckNow: () => void updater.checkNow(),
                onViewUpdate: () => updater.openOffer(),
                onDownloadAndInstall: () => void updater.download(),
                onCancelDownload: () => void updater.cancel(),
                onRestartToUpdate: () => void confirmAndApplyUpdate(),
                onRetry: () => {
                  if (updater.snapshot?.targetVersion) {
                    void updater.download()
                  } else {
                    void updater.checkNow()
                  }
                },
                onOpenReleasePage: () => void openWebPage(`${REPOSITORY}/releases`),
                onSwitchToPortable: () => updater.switchToPortable(),
                onRepairInstallation: () => updater.repairInstallation(),
                onChangeMode: (mode) => void updater.setMode(mode),
              }
            : undefined
        }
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
        isInert={isCovered}
        onBack={() => void navigate(goBack)}
        onNavigate={(next) => void navigate((navigation) => goTo(navigation, next))}
        onThemeChange={changeTheme}
        isDev={settings.isDev}
        updaterButton={
          updater.snapshot && !settings.isDev ? (
            <TitleBarUpdateButton
              snapshot={updater.snapshot}
              onClick={() => {
                if (updater.snapshot?.phase === "ready") {
                  void confirmAndApplyUpdate()
                } else {
                  updater.openOffer()
                }
              }}
            />
          ) : undefined
        }
      />
      <main
        inert={isCovered}
        className="min-h-0 flex-1 overflow-hidden rounded-tl-[10px] border-t border-l border-line bg-layer"
      >
        {pages[page]()}
      </main>
      {dragAction !== "none" && !isOverPart ? (
        <FileDragOverlay action={dragAction} />
      ) : (
        isOpening && <Notice text={strings.files.opening} />
      )}
      {building && (
        <IconBuilderDialog
          builder={folderBuilder}
          pane={building.pane}
          isInert={dialog !== undefined}
          isDropTarget={draggedPlace === "builderDialog"}
          onPickSaved={async (id) => {
            await receiveFrom(pickSavedIcon(building.picker, id))
            closeBuilder()
          }}
          onPickBuiltIn={async (id, style) => {
            await folderBuilder.pickBuiltIn(id, style)
            showBuilder()
          }}
          onUse={async (saves) => {
            const folder = await pickBuiltIcon(building.picker, saves)
            if (folder === null) return folderBuilder.refresh()
            receive(folder)
            closeBuilder()
          }}
          onClose={closeBuilder}
        />
      )}
      {hasUnseenChanges && !settings.showsWhatsNew && !isToastDismissed && !isCovered && (
        <div className="absolute right-4 bottom-4 z-10">
          <WhatsNewFallbackToast
            currentVersion={settings.version}
            previousVersion={settings.updatedFrom}
            onOpenWhatsNew={() => setWhatsNew("changes")}
            onDismiss={() => setIsToastDismissed(true)}
          />
        </div>
      )}
      {whatsNew && (
        <div inert={dialog !== undefined}>
          <WhatsNew
            view={whatsNew}
            settings={settings}
            onShow={setWhatsNew}
            onClose={closeWhatsNew}
          />
        </div>
      )}
      {updater.offerState && (
        <div inert={dialog !== undefined}>
          <WhatsNewModal
            open={updater.offerOpen}
            mode="offer"
            appName={strings.appName}
            appIcon={<img src={appIcon} alt="" draggable={false} />}
            repoUrl={REPOSITORY}
            currentVersion={settings.version}
            releases={updater.offerReleases}
            offer={updater.offerState}
            reducedMotion={window.matchMedia("(prefers-reduced-motion: reduce)").matches}
            manageTooltips={false}
            onInstallUpdate={() => {
              if (updater.offerState?.phase === "ready") {
                void confirmAndApplyUpdate()
              } else {
                void updater.download()
              }
            }}
            onCancelDownload={() => void updater.cancel()}
            onRetryUpdate={() => void updater.download()}
            onOpenExternal={(address) => void openWebPage(address)}
            onClose={updater.closeOffer}
          />
        </div>
      )}
      {dialog}
    </div>
  )
}
