import { useCallback, useLayoutEffect, useRef, useState, type ReactNode } from "react"
import { flushSync } from "react-dom"
import { columnsIn, drawnTiles, heightOf, placeOf, rowAt, tileAfterKey, type TileSize } from "./tileGrid"
import { useElementSize } from "./useElementSize"

type TileListProps<Item> = {
  label: string
  items: readonly Item[]
  size: TileSize
  keyOf: (item: Item) => string | number
  tooltipOf: (item: Item) => string
  /** What a tile says to a screen reader, for one showing only a picture. */
  nameOf?: (item: Item) => string
  /** The chosen item's index, or -1. */
  chosen?: number
  /** The arrows pick each tile they reach. */
  picksOnMove?: boolean
  onPick: (item: Item) => void
  onDoubleClick?: (item: Item) => void
  onMenu?: (item: Item, event: React.MouseEvent) => void
  children: (item: Item) => ReactNode
}

/**
 * Tiles to pick one from. Only the rows near the view exist, so thousands scroll like a few. The element marked `data-scroller`
 * around them scrolls them, along with anything above them.
 */
export function TileList<Item>({
  label,
  items,
  size,
  keyOf,
  tooltipOf,
  nameOf,
  chosen = -1,
  picksOnMove = false,
  onPick,
  onDoubleClick,
  onMenu,
  children,
}: TileListProps<Item>) {
  const list = useRef<HTMLDivElement>(null)
  const scroller = useRef<HTMLElement>(null)
  // The parent's own reference to it isn't set yet when this is first measured.
  const attach = useCallback((element: HTMLDivElement | null) => {
    list.current = element
    scroller.current = element?.closest<HTMLElement>("[data-scroller]") ?? null
  }, [])
  const { width } = useElementSize(list)
  const { height } = useElementSize(scroller)
  const [firstRow, setFirstRow] = useState(0)
  const [focused, setFocused] = useState<number | null>(null)

  const count = items.length
  const columns = columnsIn(size, width)
  // Tab enters the list at one tile, and the arrows go on from there.
  const keyboardTile = Math.min(focused ?? Math.max(0, chosen), count - 1)

  // After every drawing too: what is above the tiles can have grown.
  useLayoutEffect(() => {
    const element = scroller.current!
    const measure = () => {
      const scrolled = element.getBoundingClientRect().top - list.current!.getBoundingClientRect().top
      setFirstRow(rowAt(size, scrolled))
    }
    measure()
    element.addEventListener("scroll", measure)
    return () => element.removeEventListener("scroll", measure)
  })

  const onKeyDown = (event: React.KeyboardEvent) => {
    const next = tileAfterKey(keyboardTile, event.key, columns, count)
    if (next === null) return
    event.preventDefault()
    flushSync(() => setFocused(next))
    list.current!.querySelector<HTMLElement>(`[data-tile="${next}"]`)!.focus()
    if (picksOnMove && next !== keyboardTile) onPick(items[next])
  }

  return (
    <div
      ref={attach}
      role="listbox"
      aria-label={label}
      className="relative"
      style={{ height: heightOf(size, count, columns) }}
      onKeyDown={onKeyDown}
      onBlur={() => setFocused(null)}
    >
      {drawnTiles(size, { count, columns, firstRow, height }, keyboardTile).map((index) => {
        const item = items[index]
        return (
          <button
            key={keyOf(item)}
            type="button"
            role="option"
            data-tile={index}
            tabIndex={index === keyboardTile ? 0 : -1}
            aria-label={nameOf?.(item)}
            aria-selected={index === chosen}
            aria-setsize={count}
            aria-posinset={index + 1}
            data-tooltip={tooltipOf(item)}
            onFocus={() => setFocused(index)}
            onClick={() => onPick(item)}
            onDoubleClick={() => onDoubleClick?.(item)}
            onContextMenu={(event) => onMenu?.(item, event)}
            className="absolute flex scroll-my-1 flex-col items-center rounded-lg border border-line bg-card ring-accent outline-offset-1 hover:ring-2 focus-visible:outline-2 focus-visible:outline-signature-text aria-selected:border-accent aria-selected:bg-active"
            style={{ ...placeOf(size, index, columns), width: size.width, height: size.height }}
          >
            {children(item)}
          </button>
        )
      })}
    </div>
  )
}
