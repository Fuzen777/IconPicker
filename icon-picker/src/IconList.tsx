import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import { builtInPictureAddress, findBuiltInIcons } from "./api"
import type { BuiltInIconStyle } from "./bindings/BuiltInIconStyle"
import type { BuiltInIconView } from "./bindings/BuiltInIconView"
import type { SavedIconView } from "./bindings/SavedIconView"
import { SavedIconList } from "./SavedIconList"
import { SegmentedControl } from "./SegmentedControl"
import { strings } from "./strings"
import { TextBox } from "./TextBox"
import { textColor, watchTheme } from "./themeColor"
import { builtInIconTile } from "./tileGrid"
import { TileList } from "./TileList"

const text = strings.iconList
const SEARCH_DELAY = 200
const PICTURE_SIZE = 32

type IconListProps = {
  /** Listed first. None in the builder itself, which only takes a glyph. */
  savedIcons?: readonly SavedIconView[]
  onPickSaved?: (id: string) => void
  onPickBuiltIn: (id: string, style: BuiltInIconStyle) => void
}

/** The built-in icons, with a search, and the saved ones above them. */
export function IconList({ savedIcons = [], onPickSaved, onPickBuiltIn }: IconListProps) {
  const scroller = useRef<HTMLDivElement>(null)
  const [query, setQuery] = useState("")
  const [searched, setSearched] = useState("")
  const [style, setStyle] = useState<BuiltInIconStyle>("Regular")
  /** The icons found, and the style they are drawn in. None before the first answer. */
  const [found, setFound] = useState<{ icons: BuiltInIconView[]; style: BuiltInIconStyle } | null>(null)
  const color = useSyncExternalStore(watchTheme, textColor)

  useEffect(() => {
    const timer = setTimeout(() => setSearched(query.trim()), SEARCH_DELAY)
    return () => clearTimeout(timer)
  }, [query])

  useEffect(() => {
    let isCurrent = true
    void findBuiltInIcons(searched, style).then((icons) => {
      if (!isCurrent) return
      setFound({ icons, style })
      // The best matches come first.
      scroller.current?.scrollTo({ top: 0 })
    })
    return () => {
      isCurrent = false
    }
  }, [searched, style])

  const shownSaved = savedIcons.filter((icon) => icon.name.toLowerCase().includes(searched.toLowerCase()))
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <TextBox
          autoFocus
          type="search"
          aria-label={text.search}
          placeholder={text.search}
          value={query}
          className="min-w-40 flex-1"
          onChange={setQuery}
        />
        <SegmentedControl label={text.style} value={style} options={text.styles} onChange={setStyle} />
      </div>
      <div ref={scroller} data-scroller className="-mx-1 min-h-0 flex-1 overflow-y-auto">
        {shownSaved.length > 0 && (
          <>
            <h3 className="px-1 pb-1 font-semibold">{strings.myIcons.title}</h3>
            <SavedIconList icons={shownSaved} onPick={(id) => onPickSaved?.(id)} />
            <h3 className="px-1 pt-3 pb-1 font-semibold">{strings.builder.builtInIcons}</h3>
          </>
        )}
        {found?.icons.length === 0 && <p className="px-1 py-3 text-fg-secondary">{text.noMatch}</p>}
        {found && found.icons.length > 0 && (
          <TileList
            label={strings.builder.builtInIcons}
            items={found.icons}
            size={builtInIconTile}
            keyOf={(icon) => icon.id}
            tooltipOf={(icon) => icon.name}
            nameOf={(icon) => icon.name}
            onPick={(icon) => onPickBuiltIn(icon.id, found.style)}
          >
            {(icon) => (
              <span className="flex size-full items-center justify-center">
                <img
                  src={builtInPictureAddress(
                    icon.id,
                    found.style,
                    color,
                    Math.round(PICTURE_SIZE * window.devicePixelRatio),
                  )}
                  alt=""
                  draggable={false}
                  decoding="async"
                  width={PICTURE_SIZE}
                  height={PICTURE_SIZE}
                />
              </span>
            )}
          </TileList>
        )}
      </div>
    </div>
  )
}
