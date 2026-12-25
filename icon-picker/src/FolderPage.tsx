import { Folder, Layers, LibraryBig } from "lucide-react"
import type { FolderView } from "./bindings/FolderView"
import type { OpenMode } from "./bindings/OpenMode"
import { Button, UnavailableButton } from "./Button"
import { Searching } from "./IconPickerPanel"
import { SingleView } from "./SingleView"
import { strings } from "./strings"

const text = strings.folder

type FolderPageProps = {
  folder: FolderView
  columnWidth: number
  onColumnWidthChange: (width: number) => void
  onChangeFolder: () => void
  onSwitchMode: (mode: OpenMode) => void
  /** Takes the folder as each action leaves it. */
  onChange: (folder: Promise<FolderView | null>) => Promise<void>
}

export function FolderPage({ folder, onChangeFolder, onSwitchMode, ...props }: FolderPageProps) {
  return (
    <div className="flex h-full flex-col gap-3 px-6 pt-4 pb-6">
      <header className="flex items-center gap-3">
        <Folder size={20} strokeWidth={1.75} aria-hidden className="shrink-0 text-fg-secondary" />
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-lg font-semibold" data-tooltip={folder.folder}>
            {folder.folder}
          </h1>
          {folder.shortcut !== null && (
            <p className="truncate text-xs text-fg-secondary" data-tooltip={folder.shortcut}>
              {text.openedThrough(folder.shortcut)}
            </p>
          )}
        </div>
        <UnavailableButton icon={LibraryBig} label={text.library} />
        <Button variant="secondary" onClick={onChangeFolder}>
          {text.changeFolder}
        </Button>
      </header>
      <ModeSwitch folder={folder} onSwitch={onSwitchMode} />
      {folder.mode === null ? (
        <Searching text={text.detecting} />
      ) : folder.single ? (
        <SingleView key={folder.single.picker.id} folder={folder.folder} single={folder.single} {...props} />
      ) : (
        <BatchNotBuilt canBeSingle={folder.canBeSingle} onUseSingle={() => onSwitchMode("single")} />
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

function BatchNotBuilt({ canBeSingle, onUseSingle }: { canBeSingle: boolean; onUseSingle: () => void }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 text-center">
      <Layers size={32} strokeWidth={1.5} aria-hidden className="text-fg-muted" />
      <h2 className="font-semibold">{strings.notAvailable}</h2>
      <p className="text-fg-secondary">{canBeSingle ? text.batchNotBuilt : text.batchNotBuiltDrive}</p>
      {canBeSingle && (
        <div className="mt-2">
          <Button variant="secondary" onClick={onUseSingle}>
            {text.useSingle}
          </Button>
        </div>
      )}
    </div>
  )
}
