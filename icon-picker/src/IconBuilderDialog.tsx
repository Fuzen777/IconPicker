import { useEffect, useEffectEvent, useId, useState } from "react"
import type { SavedIconView } from "./bindings/SavedIconView"
import { loadMyIcons } from "./api"
import { Button } from "./Button"
import { Checkbox } from "./Checkbox"
import { PartDropTarget } from "./FileDragOverlay"
import { IconBuilder } from "./IconBuilder"
import { IconList } from "./IconList"
import { strings } from "./strings"
import type { Builder } from "./useBuilder"

const text = strings.builderDialog

type IconBuilderDialogProps = {
  builder: Builder
  /** The icons to pick from come first, or the builder at once. */
  pane: "list" | "builder"
  /** Another dialog is over this one. */
  isInert: boolean
  isDropTarget: boolean
  onPickSaved: (id: string) => Promise<void>
  onPickBuiltIn: Builder["pickBuiltIn"]
  /** Uses the icon built, saving it to My Icons first when asked. */
  onUse: (saves: boolean) => Promise<void>
  onClose: () => void
}

/** Opened from a folder's icon picker: the saved and built-in icons, then the builder for the one to give a look. */
export function IconBuilderDialog(props: IconBuilderDialogProps) {
  const { builder, pane, isInert, onClose } = props
  const { view } = builder
  const id = useId()
  const [savedIcons, setSavedIcons] = useState<SavedIconView[]>([])
  const [saves, setSaves] = useState(false)
  const [isWorking, setIsWorking] = useState(false)

  useEffect(() => void loadMyIcons().then(setSavedIcons), [])

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.key === "Escape" && !isInert && !isWorking) onClose()
  })
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event)
    window.addEventListener("keydown", listener)
    return () => window.removeEventListener("keydown", listener)
  }, [])

  const work = async (action: () => Promise<void>) => {
    setIsWorking(true)
    try {
      await action()
    } finally {
      setIsWorking(false)
    }
  }

  return (
    <div
      inert={isInert}
      className="absolute inset-x-0 top-12 bottom-0 z-20 flex items-center justify-center bg-scrim p-6"
    >
      <div
        role="dialog"
        aria-modal
        aria-labelledby={`${id}-title`}
        className="relative flex h-full max-h-170 w-full max-w-245 flex-col gap-4 overflow-hidden rounded-xl border border-line-strong bg-page p-5 shadow-float"
      >
        <h2 id={`${id}-title`} className="text-lg font-semibold">
          {pane === "list" ? text.listTitle : text.title}
        </h2>
        {pane === "list" ? (
          <IconList
            savedIcons={savedIcons}
            onPickSaved={(id) => void work(() => props.onPickSaved(id))}
            onPickBuiltIn={(id, style) => void props.onPickBuiltIn(id, style)}
          />
        ) : (
          <IconBuilder builder={builder} />
        )}
        <div className="flex flex-wrap items-center justify-end gap-2">
          {pane === "builder" && (
            <label className="mr-auto flex min-h-8 items-center gap-2">
              <Checkbox checked={saves} onChange={(event) => setSaves(event.target.checked)} />
              {view?.editedIcon ? text.saveChanges : text.save}
            </label>
          )}
          <Button autoFocus={pane === "builder"} variant="ghost" disabled={isWorking} onClick={onClose}>
            {strings.cancel}
          </Button>
          {pane === "builder" && (
            <Button
              variant="primary"
              disabled={!view || view.source === null}
              isLoading={isWorking}
              onClick={() => void work(() => props.onUse(saves))}
            >
              {text.use}
            </Button>
          )}
        </div>
        {props.isDropTarget && <PartDropTarget className="justify-center rounded-xl" />}
      </div>
    </div>
  )
}
