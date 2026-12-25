import { useCallback, useEffect, useState } from "react"
import { Copy, CopyPlus, FileText, Folder, FolderOpen, Palette, Pencil, TextCursorInput, Trash2 } from "lucide-react"
import { copySavedIcon, openSavedIconFolder } from "./api"
import { Button, IconButton } from "./Button"
import { myIconsList } from "./columnWidth"
import { ContextMenu, type OpenMenu } from "./ContextMenu"
import { Divider } from "./Divider"
import { PartDropTarget } from "./FileDragOverlay"
import { IconBuilder } from "./IconBuilder"
import { menuPlace } from "./placement"
import { SavedIconList } from "./SavedIconList"
import { strings } from "./strings"
import { useColumnWidth } from "./useColumnWidth"
import type { MyIcons } from "./useMyIcons"

const text = strings.myIcons

type MyIconsPageProps = {
  myIcons: MyIcons
  /** The part files are dragged over. */
  dropTarget: "savedIcons" | "builder" | null
  listWidth: number
  onListWidthChange: (width: number) => void
}

/** The saved icons, and the builder that makes and edits them. */
export function MyIconsPage({ myIcons, dropTarget, listWidth, onListWidthChange }: MyIconsPageProps) {
  const { builder, icons, selected, selectedIcon, open } = myIcons
  const { view, divider } = useColumnWidth(myIconsList, listWidth, onListWidthChange)
  const [menu, setMenu] = useState<OpenMenu | null>(null)
  const closeMenu = useCallback(() => setMenu(null), [])

  useEffect(() => void open(), [open])

  const actions = selectedIcon && {
    edit: () => void myIcons.edit(selectedIcon.id),
    duplicate: () => void myIcons.duplicate(selectedIcon),
    rename: () => void myIcons.rename(selectedIcon),
    remove: () => void myIcons.remove(selectedIcon),
  }

  const openMenu = (id: string, event: React.MouseEvent) => {
    const icon = icons?.find((icon) => icon.id === id)
    if (!icon) return
    myIcons.select(id)
    setMenu({
      ...menuPlace(event),
      items: [
        { icon: Pencil, label: text.edit, onPick: () => void myIcons.edit(id) },
        { icon: CopyPlus, label: text.duplicate, onPick: () => void myIcons.duplicate(icon) },
        { icon: TextCursorInput, label: text.rename, onPick: () => void myIcons.rename(icon) },
        { icon: Trash2, label: text.delete, onPick: () => void myIcons.remove(icon), isDestructive: true },
        { icon: FolderOpen, label: text.openFolder, onPick: () => void openSavedIconFolder(id), startsGroup: true },
        { icon: FileText, label: text.copyIconPath, onPick: () => void copySavedIcon(id, "iconPath") },
        { icon: Folder, label: text.copyFolderPath, onPick: () => void copySavedIcon(id, "folderPath") },
        { icon: Copy, label: text.copyIcon, onPick: () => void copySavedIcon(id, "icon") },
      ],
    })
  }

  return (
    <div className="flex h-full flex-col gap-3 px-6 pt-4 pb-6">
      <h1 className="flex min-h-8 items-center text-lg font-semibold">{text.title}</h1>
      <div ref={view} className="flex min-h-0 flex-1">
        <section
          data-saved-icons
          aria-label={text.saved}
          className="relative flex shrink-0 flex-col gap-3"
          style={{ width: divider.width }}
        >
          <div className="flex flex-wrap items-center gap-1">
            <Button variant="primary" onClick={() => void myIcons.startNew()}>
              {text.newIcon}
            </Button>
            <IconButton icon={Pencil} label={text.edit} disabled={!actions} onClick={actions?.edit} />
            <IconButton icon={CopyPlus} label={text.duplicate} disabled={!actions} onClick={actions?.duplicate} />
            <IconButton icon={TextCursorInput} label={text.rename} disabled={!actions} onClick={actions?.rename} />
            <IconButton icon={Trash2} label={text.delete} disabled={!actions} onClick={actions?.remove} />
          </div>
          <div data-scroller className="-ml-1 min-h-0 flex-1 overflow-y-auto">
            {icons?.length === 0 ? (
              <div className="mx-auto flex h-full max-w-90 flex-col items-center justify-center gap-2 px-4 text-center">
                <Palette size={32} strokeWidth={1.5} aria-hidden className="text-fg-muted" />
                <h2 className="font-semibold">{text.noneTitle}</h2>
                <p className="mb-2 text-fg-secondary">{text.none}</p>
                <Button variant="secondary" onClick={() => void myIcons.startFromBuiltIn()}>
                  {text.browseBuiltIn}
                </Button>
              </div>
            ) : (
              icons && (
                <SavedIconList
                  icons={icons}
                  selected={selected}
                  picksOnMove
                  onPick={myIcons.select}
                  onOpen={(id) => void myIcons.edit(id)}
                  onMenu={openMenu}
                />
              )
            )}
          </div>
          {dropTarget === "savedIcons" && (
            <PartDropTarget className="-m-2 justify-center rounded-lg" label={strings.files.startIcon} />
          )}
        </section>
        <Divider label={text.resize} {...divider} />
        <section data-builder aria-label={text.builder} className="relative flex min-w-0 flex-1 flex-col gap-4">
          <IconBuilder builder={builder} />
          <div>
            <Button
              variant="primary"
              disabled={!builder.view || builder.view.source === null}
              isLoading={myIcons.isSaving}
              onClick={() => void myIcons.save()}
            >
              {text.save}
            </Button>
          </div>
          {dropTarget === "builder" && <PartDropTarget className="-m-2 justify-center rounded-lg" />}
        </section>
      </div>
      {menu && <ContextMenu menu={menu} onClose={closeMenu} />}
    </div>
  )
}
