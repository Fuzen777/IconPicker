import { useState } from "react"
import { FolderSearch, ImageOff, LoaderCircle, Palette, SlidersHorizontal } from "lucide-react"
import {
  browseForIcon,
  dismissFilesWithoutIcon,
  includeShortcuts,
  leaveModule,
  pickIcon,
  showAllIcons,
} from "./api"
import type { FolderView } from "./bindings/FolderView"
import type { PickerView } from "./bindings/PickerView"
import { Button, UnavailableButton } from "./Button"
import { IconGrid } from "./IconGrid"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"

const text = strings.picker

type IconPickerPanelProps = {
  picker: PickerView
  /** Takes the folder as each action leaves it. */
  onChange: (folder: Promise<FolderView | null>) => Promise<void>
}

/** The icons one folder can take, with the ways to add others. */
export function IconPickerPanel({ picker, onChange }: IconPickerPanelProps) {
  const [isBrowsing, setIsBrowsing] = useState(false)
  const { id, icons, count, module, filesWithoutIcon } = picker

  const browse = async () => {
    setIsBrowsing(true)
    try {
      await onChange(browseForIcon(id, text.fileKind))
    } finally {
      setIsBrowsing(false)
    }
  }

  const heading =
    module !== null ? text.inModule(module, count) : picker.isSearching ? text.found : text.foundCount(count)

  return (
    <section aria-label={heading} className="flex min-w-0 flex-1 flex-col gap-2">
      <div className="flex min-h-8 flex-wrap items-center gap-x-4 gap-y-1">
        <h2 className="min-w-0 flex-1 truncate font-semibold" data-tooltip={heading}>
          {heading}
        </h2>
        {module === null ? (
          <label className="flex h-8 items-center gap-2" data-tooltip={text.includeShortcutsHint}>
            <input
              type="checkbox"
              checked={picker.includesShortcuts}
              onChange={(event) => void onChange(includeShortcuts(id, event.target.checked))}
              className="size-4 accent-signature-text outline-offset-2 focus-visible:outline-2 focus-visible:outline-signature-text"
            />
            {text.includeShortcuts}
          </label>
        ) : (
          <Button variant="ghost" onClick={() => void onChange(leaveModule(id))}>
            {text.back}
          </Button>
        )}
      </div>
      <div className="flex flex-wrap gap-2">
        <Button variant="secondary" icon={FolderSearch} isLoading={isBrowsing} onClick={() => void browse()}>
          {text.browse}
        </Button>
        <UnavailableButton icon={Palette} label={text.icons} />
        <UnavailableButton icon={SlidersHorizontal} label={text.customize} />
      </div>
      {filesWithoutIcon.length > 0 && (
        <StatusMessage
          tone="warning"
          lines={[text.noIcon(filesWithoutIcon.join(", "))]}
          onDismiss={() => void onChange(dismissFilesWithoutIcon(id))}
        />
      )}
      {picker.isSearchStopped && module === null && <p className="text-xs text-fg-secondary">{text.stopped}</p>}
      {/* The tiles keep room for their rings, and line up with what is above them all the same. */}
      <div className="-mx-1 min-h-0 flex-1">
        {count > 0 ? (
          <IconGrid
            // A file's icons start from their top, and leaving them comes back to the folder's.
            key={module}
            label={heading}
            icons={icons}
            choice={picker.choice}
            onPick={(icon) => void onChange(pickIcon(id, icon))}
          />
        ) : picker.isSearching ? (
          <Searching text={text.searching} />
        ) : (
          <div className="mx-auto flex h-full max-w-90 flex-col items-center justify-center gap-2 text-center">
            <ImageOff size={32} strokeWidth={1.5} aria-hidden className="text-fg-muted" />
            <h3 className="font-semibold">{text.noneTitle}</h3>
            <p className="text-fg-secondary">{text.none}</p>
          </div>
        )}
      </div>
      {icons.length < count && (
        <div>
          <Button variant="ghost" onClick={() => void onChange(showAllIcons(id))}>
            {text.showAll(count)}
          </Button>
        </div>
      )}
    </section>
  )
}

/** Work on a folder, in the middle of where its result will be. */
export function Searching({ text }: { text: string }) {
  return (
    <div role="status" className="flex h-full flex-col items-center justify-center gap-3 text-fg-secondary">
      <LoaderCircle size={24} aria-hidden className="motion-safe:animate-spin" />
      {text}
    </div>
  )
}
