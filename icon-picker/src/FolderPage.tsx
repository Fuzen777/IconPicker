import { Folder, LibraryBig } from "lucide-react"
import { setLibrary } from "./api"
import type { FolderView } from "./bindings/FolderView"
import type { OpenMode } from "./bindings/OpenMode"
import { BatchView, type BatchDropTarget } from "./BatchView"
import { Button, ToggleButton } from "./Button"
import { Checkbox } from "./Checkbox"
import type { DialogContent } from "./Dialog"
import { titleOf, tooltipOfFolders } from "./files"
import { Searching } from "./IconPickerPanel"
import { SingleView } from "./SingleView"
import { strings } from "./strings"

const text = strings.folder

type FolderPageProps = {
  folder: FolderView
  /** The part of Batch files are dragged over. */
  dropTarget: BatchDropTarget
  columnWidth: number
  onColumnWidthChange: (width: number) => void
  panelWidth: number
  onPanelWidthChange: (width: number) => void
  onChangeFolder: () => void
  onSwitchMode: (mode: OpenMode) => void
  onSearchDeep: (isDeep: boolean) => void
  ask: (content: DialogContent) => Promise<boolean>
  /** Takes the folder as each action leaves it. */
  onChange: (folder: Promise<FolderView | null>) => Promise<void>
}

export function FolderPage(props: FolderPageProps) {
  const { folder, onChange } = props
  const isOneFolder = folder.folders.length === 1
  const deepSearch = folder.mode === "batch" && (
    <label className="flex h-8 shrink-0 items-center gap-2" data-tooltip={text.deepSearchHint}>
      <Checkbox checked={folder.isDeep} onChange={(event) => props.onSearchDeep(event.target.checked)} />
      {text.deepSearch}
    </label>
  )
  return (
    <div className="flex h-full flex-col gap-3 px-6 pt-4 pb-6">
      <header className="flex min-h-8 items-center gap-3">
        <Folder size={20} strokeWidth={1.75} aria-hidden className="shrink-0 text-fg-secondary" />
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-lg font-semibold" data-tooltip={tooltipOfFolders(folder.folders)}>
            {titleOf(folder.folders)}
          </h1>
          {folder.shortcut !== null && (
            <p className="truncate text-xs text-fg-secondary" data-tooltip={folder.shortcut}>
              {text.openedThrough(folder.shortcut)}
            </p>
          )}
        </div>
        {isOneFolder ? (
          <>
            <ToggleButton
              icon={LibraryBig}
              isOn={folder.isLibrary}
              data-tooltip={text.libraryHint}
              onClick={() => void onChange(setLibrary(!folder.isLibrary))}
            >
              {text.library}
            </ToggleButton>
            <Button variant="secondary" onClick={props.onChangeFolder}>
              {text.changeFolder}
            </Button>
          </>
        ) : (
          deepSearch
        )}
      </header>
      {isOneFolder && (
        <div className="flex min-h-8 items-center justify-between gap-4">
          <ModeSwitch folder={folder} onSwitch={props.onSwitchMode} />
          {deepSearch}
        </div>
      )}
      {folder.single ? (
        <SingleView
          key={folder.single.picker.id}
          folder={folder}
          single={folder.single}
          columnWidth={props.columnWidth}
          onColumnWidthChange={props.onColumnWidthChange}
          onChange={onChange}
        />
      ) : folder.batch ? (
        <BatchView
          key={folder.batch.id}
          folder={folder}
          batch={folder.batch}
          dropTarget={props.dropTarget}
          panelWidth={props.panelWidth}
          onPanelWidthChange={props.onPanelWidthChange}
          ask={props.ask}
          onChange={onChange}
        />
      ) : (
        <Searching text={text.detecting} />
      )}
    </div>
  )
}

const modes: { mode: OpenMode; label: string }[] = [
  { mode: "single", label: text.single },
  { mode: "batch", label: text.batch },
]

function ModeSwitch({ folder, onSwitch }: { folder: FolderView; onSwitch: (mode: OpenMode) => void }) {
  return (
    <div role="group" aria-label={text.mode} className="flex h-8 w-fit gap-0.5 rounded-lg border border-line bg-control p-0.5">
      {modes.map(({ mode, label }) => (
        <button
          key={mode}
          type="button"
          aria-pressed={folder.mode === mode}
          disabled={folder.mode === null || (mode === "single" && !folder.canBeSingle)}
          onClick={() => folder.mode !== mode && onSwitch(mode)}
          className="min-w-20 rounded-md border border-transparent px-3 text-fg-secondary outline-offset-1 hover:text-fg focus-visible:outline-2 focus-visible:outline-signature-text disabled:pointer-events-none disabled:opacity-50 aria-pressed:border-accent aria-pressed:bg-active aria-pressed:font-medium aria-pressed:text-fg"
        >
          {label}
        </button>
      ))}
    </div>
  )
}
