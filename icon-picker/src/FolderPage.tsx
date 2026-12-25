import { Folder, LibraryBig } from "lucide-react"
import { setLibrary } from "./api"
import type { FolderView } from "./bindings/FolderView"
import type { OpenMode } from "./bindings/OpenMode"
import { BatchView, type BatchDropTarget } from "./BatchView"
import { Button, ToggleButton } from "./Button"
import { Checkbox } from "./Checkbox"
import type { DialogContent } from "./Dialog"
import { titleOf, tooltipOfFolders } from "./files"
import { Searching, type BuildStart } from "./IconPickerPanel"
import { SegmentedControl } from "./SegmentedControl"
import { SingleView } from "./SingleView"
import { strings } from "./strings"
import type { ShowDialog } from "./useDialogs"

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
  show: ShowDialog
  /** Takes the folder as each action leaves it. */
  onChange: (folder: Promise<FolderView | null>) => Promise<void>
  /** Opens the saved and built-in icons, or the builder, for one of its pickers. */
  onBuild: (picker: number, start: BuildStart) => Promise<void>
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
          ask={props.ask}
          show={props.show}
          onChange={onChange}
          onBuild={props.onBuild}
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
          onBuild={props.onBuild}
        />
      ) : (
        <Searching text={text.detecting} />
      )}
    </div>
  )
}

function ModeSwitch({ folder, onSwitch }: { folder: FolderView; onSwitch: (mode: OpenMode) => void }) {
  const isUnknown = folder.mode === null
  return (
    <SegmentedControl
      label={text.mode}
      value={folder.mode}
      options={[
        { value: "single", label: text.single, isDisabled: isUnknown || !folder.canBeSingle },
        { value: "batch", label: text.batch, isDisabled: isUnknown },
      ]}
      onChange={onSwitch}
    />
  )
}
