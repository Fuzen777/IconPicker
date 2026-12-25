import { useRef, useState } from "react"
import { flushSync } from "react-dom"
import type { IconView } from "./bindings/IconView"
import { IconPicture } from "./IconPicture"
import { detailOf, tooltipOf } from "./iconText"
import { strings } from "./strings"
import { columnsIn, drawnTiles, heightOf, placeOf, rowAt, TILE_HEIGHT, TILE_WIDTH, tileAfterKey } from "./tileGrid"
import { useElementSize } from "./useElementSize"

type IconGridProps = {
  label: string
  icons: readonly IconView[]
  choice: number | null
  onPick: (icon: number) => void
}

/** Icons to pick one from. Only the rows near the view exist, so thousands scroll like a few. */
export function IconGrid({ label, icons, choice, onPick }: IconGridProps) {
  const scroller = useRef<HTMLDivElement>(null)
  const { width, height } = useElementSize(scroller)
  const [firstRow, setFirstRow] = useState(0)
  const [focused, setFocused] = useState<number | null>(null)

  const count = icons.length
  const columns = columnsIn(width)
  const chosen = icons.findIndex((icon) => icon.id === choice)
  // Tab enters the grid at one tile, and the arrows go on from there.
  const keyboardTile = Math.min(focused ?? Math.max(0, chosen), count - 1)

  const onKeyDown = (event: React.KeyboardEvent) => {
    const next = tileAfterKey(keyboardTile, event.key, columns, count)
    if (next === null) return
    event.preventDefault()
    flushSync(() => setFocused(next))
    scroller.current!.querySelector<HTMLElement>(`[data-tile="${next}"]`)!.focus()
  }

  return (
    <div
      ref={scroller}
      role="listbox"
      aria-label={label}
      className="h-full scroll-py-1 overflow-y-auto"
      onKeyDown={onKeyDown}
      onBlur={() => setFocused(null)}
      onScroll={(event) => setFirstRow(rowAt(event.currentTarget.scrollTop))}
    >
      <div className="relative" style={{ height: heightOf(count, columns) }}>
        {drawnTiles({ count, columns, firstRow, height }, keyboardTile).map((index) => {
          const icon = icons[index]
          return (
            <button
              key={icon.id}
              type="button"
              role="option"
              data-tile={index}
              tabIndex={index === keyboardTile ? 0 : -1}
              aria-selected={index === chosen}
              aria-setsize={count}
              aria-posinset={index + 1}
              data-tooltip={tooltipOf(icon)}
              onFocus={() => setFocused(index)}
              onClick={() => onPick(icon.id)}
              className="absolute flex flex-col items-center rounded-lg border border-line bg-card px-2 pt-4 ring-accent outline-offset-1 hover:ring-2 focus-visible:outline-2 focus-visible:outline-signature-text aria-selected:border-accent aria-selected:bg-active"
              style={{ ...placeOf(index, columns), width: TILE_WIDTH, height: TILE_HEIGHT }}
            >
              <IconPicture id={icon.id} size={64} />
              <span className="mt-2 w-full truncate text-center text-xs font-medium">{icon.name}</span>
              <span className="w-full truncate text-center text-xs text-fg-secondary">{detailOf(icon)}</span>
              <span className="absolute top-1 right-1 rounded bg-scrim px-1 text-[10px] leading-4 font-medium text-on-tooltip">
                {strings.picker.badges[icon.badge]}
              </span>
            </button>
          )
        })}
      </div>
    </div>
  )
}
