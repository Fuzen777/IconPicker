import { useCallback, useRef, useState } from "react"
import * as api from "./api"
import type { SavedIconView } from "./bindings/SavedIconView"
import { strings } from "./strings"
import { useBuilder } from "./useBuilder"
import type { Dialogs } from "./useDialogs"

const text = strings.myIcons

/** My Icons: the saved icons, the one selected, and the page's builder. */
export function useMyIcons({ ask, askForText }: Omit<Dialogs, "show">) {
  const builder = useBuilder("myIcons")
  /** None before the first answer. */
  const [icons, setIcons] = useState<SavedIconView[] | null>(null)
  const [selected, setSelected] = useState<string | null>(null)
  const [isSaving, setIsSaving] = useState(false)
  const { start, refresh, show, openFile, openList } = builder
  const selectedIcon = icons?.find((icon) => icon.id === selected)
  const isDirty = builder.view?.isDirty ?? false

  const reload = async (toSelect?: string) => {
    setIcons(await api.loadMyIcons())
    if (toSelect !== undefined) setSelected(toSelect)
  }

  /** The file the page's next visit starts with. */
  const awaited = useRef<string | null>(null)
  const startOnVisit = (file: string) => {
    awaited.current = file
  }

  /** Starts the page afresh, as each visit does. */
  const open = useCallback(async () => {
    setSelected(null)
    const startIcon = async () => {
      await start()
      if (awaited.current === null) return
      await openFile(awaited.current)
      awaited.current = null
    }
    await Promise.all([startIcon(), api.loadMyIcons().then(setIcons)])
  }, [start, openFile])

  /** Whether to go on, once the icon being built is saved or let go. */
  const canDiscard = async () => {
    const { title, body, confirm } = text.discardDialog
    return !isDirty || (await ask({ title, body, confirm, isDestructive: true }))
  }

  /** Another icon in the builder, after asking about the one there. */
  const replaceIcon = async (load: () => Promise<void>) => {
    if (await canDiscard()) await load()
  }

  const startNew = () =>
    replaceIcon(async () => {
      setSelected(null)
      await start()
    })

  const startFrom = (file: string) =>
    replaceIcon(async () => {
      setSelected(null)
      await start()
      await openFile(file)
    })

  const startFromBuiltIn = () =>
    replaceIcon(async () => {
      await start()
      openList()
    })

  const edit = (id: string) => {
    setSelected(id)
    return replaceIcon(() => show(() => api.editSavedIcon(id)))
  }

  const duplicate = async ({ id, name }: SavedIconView) =>
    reload(await api.duplicateSavedIcon(id, text.duplicateName(name)))

  const rename = async ({ id, name }: SavedIconView) => {
    const { title, label, confirm } = text.renameDialog
    const newName = (await askForText({ title, confirm }, { label, value: name }))?.trim()
    if (!newName || newName === name) return
    await api.renameSavedIcon(id, newName)
    await Promise.all([reload(id), refresh()])
  }

  const remove = async ({ id, name }: SavedIconView) => {
    const { title, body, confirm } = text.deleteDialog
    if (!(await ask({ title: title(name), body, confirm, isDestructive: true }))) return
    await api.deleteSavedIcon(id)
    // The builder starts a new icon when that one was open in it.
    await Promise.all([reload(), refresh()])
  }

  const save = async () => {
    setIsSaving(true)
    try {
      const saved = await api.saveIcon()
      await Promise.all([refresh(), saved === null ? undefined : reload(saved)])
    } finally {
      setIsSaving(false)
    }
  }

  return {
    builder,
    icons,
    selected,
    selectedIcon,
    isDirty,
    isSaving,
    open,
    canDiscard,
    select: setSelected,
    startNew,
    startFrom,
    startOnVisit,
    startFromBuiltIn,
    edit,
    duplicate,
    rename,
    remove,
    save,
  }
}

export type MyIcons = ReturnType<typeof useMyIcons>
