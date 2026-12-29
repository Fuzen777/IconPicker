import { useMemo, useState } from "react"
import * as api from "./api"
import type { BuilderChange } from "./bindings/BuilderChange"
import type { BuilderPlace } from "./bindings/BuilderPlace"
import type { BuilderView } from "./bindings/BuilderView"
import type { BuiltInIconStyle } from "./bindings/BuiltInIconStyle"
import { createBuilderQueue } from "./builderQueue"

/** What a change shows at once, before the app answers. */
function shownBy(change: BuilderChange): Partial<BuilderView> {
  switch (change.type) {
    case "name":
      return { name: change.name }
    case "iconColor":
      return { iconColor: change.color }
    case "backgroundColor":
      return { backgroundColor: change.color }
    case "folderColor":
      return change.color === null ? {} : { folderColor: change.color }
    case "outlineColor":
      return { outlineColor: change.color }
    case "iconSize":
      return { iconSize: change.percent }
    case "fillZoom":
      return { fillZoom: change.percent }
    case "outline":
      return { outline: change.percent }
    default:
      return {}
  }
}

/** One of the app's builders, and what can be done with it. */
export function useBuilder(place: BuilderPlace) {
  const [view, setView] = useState<BuilderView | null>(null)
  /** The built-in icons show in place of the settings. */
  const [isListOpen, setIsListOpen] = useState(false)
  /** So does the look new icons start with. */
  const [isDefaultLookOpen, setIsDefaultLookOpen] = useState(false)

  const actions = useMemo(() => {
    const queue = createBuilderQueue((change) => api.changeBuilder(place, change), setView)
    /** Another glyph or another icon brings the settings back. */
    const show = async (load: () => Promise<BuilderView | null>) => {
      await queue.run(load)
      setIsListOpen(false)
      setIsDefaultLookOpen(false)
    }
    return {
      change: (change: BuilderChange) => {
        setView((view) => view && { ...view, ...shownBy(change) })
        void queue.change(change)
      },
      show,
      /** Starts a new icon from nothing. */
      start: () => show(() => api.startIcon(place)),
      openFile: (file: string) => show(() => api.openBuilderFile(place, file)),
      browse: (kindName: string) => show(() => api.browseForGlyph(place, kindName)),
      pickBuiltIn: (id: string, style: BuiltInIconStyle) => show(() => api.pickBuiltInIcon(place, id, style)),
      pickModuleIcon: (icon: number) => show(() => api.pickModuleIcon(place, icon)),
      leaveModule: () => queue.run(() => api.leaveBuilderModule(place)),
      /** Has new icons start with this look. */
      setAsDefault: () => queue.run(() => api.setDefaultStyle(place)),
      /** Asks for the builder again, after the app changed it by itself. */
      refresh: () => queue.run(() => api.loadBuilder(place)),
      openList: () => setIsListOpen(true),
      closeList: () => setIsListOpen(false),
      openDefaultLook: () => setIsDefaultLookOpen(true),
      /** An icon not started yet takes the look as it is now. */
      closeDefaultLook: () =>
        show(async () => {
          const view = await api.loadBuilder(place)
          return view.source === null && view.editedIcon === null ? api.startIcon(place) : view
        }),
    }
  }, [place])

  return { place, view, isListOpen, isDefaultLookOpen, ...actions }
}

export type Builder = ReturnType<typeof useBuilder>
