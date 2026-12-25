import { useLayoutEffect, useRef, useState } from "react"
import { thumbnailAddress } from "./api"
import type { SessionView } from "./bindings/SessionView"
import { strings } from "./strings"

const THUMBNAIL_SIZE = 96
const TILE_WIDTH = 120
const TILE_HEIGHT = 136
const PADDING = 12
/** Rows drawn above and below the view, so a scroll finds them ready. */
const EXTRA_ROWS = 3

type CandidateGridProps = {
  view: SessionView
  selected: number | null
  onSelect: (index: number) => void
}

/** Every candidate's thumbnail. Only the rows near the view exist, so thousands scroll like a few. */
export function CandidateGrid({ view, selected, onSelect }: CandidateGridProps) {
  const scroller = useRef<HTMLDivElement>(null)
  const [size, setSize] = useState({ width: 0, height: 0 })
  const [firstRow, setFirstRow] = useState(0)

  useLayoutEffect(() => {
    const element = scroller.current!
    const observer = new ResizeObserver(() => setSize({ width: element.clientWidth, height: element.clientHeight }))
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  const columns = Math.max(1, Math.floor((size.width - 2 * PADDING) / TILE_WIDTH))
  const rowCount = Math.ceil(view.candidates.length / columns)
  const start = Math.max(0, firstRow - EXTRA_ROWS) * columns
  const visibleRows = Math.ceil(size.height / TILE_HEIGHT) + 1
  const end = Math.min(rowCount, firstRow + visibleRows + EXTRA_ROWS) * columns
  const pixels = Math.round(THUMBNAIL_SIZE * window.devicePixelRatio)

  return (
    <div
      ref={scroller}
      role="listbox"
      aria-label={strings.candidates}
      className="min-h-0 flex-1 overflow-y-auto"
      onScroll={(event) => setFirstRow(Math.floor(event.currentTarget.scrollTop / TILE_HEIGHT))}
    >
      <div className="relative" style={{ height: rowCount * TILE_HEIGHT + 2 * PADDING }}>
        {view.candidates.slice(start, end).map((candidate, offset) => {
          const index = start + offset
          const left = PADDING + (index % columns) * TILE_WIDTH
          const top = PADDING + Math.floor(index / columns) * TILE_HEIGHT
          return (
            <button
              key={index}
              type="button"
              role="option"
              aria-selected={index === selected}
              onClick={() => onSelect(index)}
              className="absolute flex flex-col items-center gap-1 rounded-lg p-2 text-xs text-fg-secondary outline-signature-text hover:bg-control hover:text-fg focus-visible:outline-2 aria-selected:bg-active aria-selected:text-fg"
              style={{ left, top, width: TILE_WIDTH - 4, height: TILE_HEIGHT - 4 }}
            >
              <img
                src={thumbnailAddress(view.generation, index, pixels)}
                alt=""
                draggable={false}
                decoding="async"
                className="object-contain"
                style={{ width: THUMBNAIL_SIZE, height: THUMBNAIL_SIZE }}
              />
              <span className="w-full truncate text-center">{candidate.name}</span>
            </button>
          )
        })}
      </div>
    </div>
  )
}
