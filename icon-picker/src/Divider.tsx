import { useState } from "react"
import {
  defaultWidth,
  DIVIDER_WIDTH,
  narrowestWidth,
  widestIn,
  widthAfterKey,
  widthAfterMove,
  type ResizableColumn,
} from "./columnWidth"
import { strings } from "./strings"

type DividerProps = {
  column: ResizableColumn
  label: string
  /** The column's width as shown. */
  width: number
  viewWidth: number
  onResize: (width: number) => void
  /** The width to keep, once a drag ends or a key is pressed. */
  onResized: (width: number) => void
}

/** The line between two columns, which moves by whole tiles of the one it resizes. */
export function Divider({ column, label, width, viewWidth, onResize, onResized }: DividerProps) {
  const [start, setStart] = useState<{ x: number; width: number } | null>(null)
  const widest = widestIn(column, viewWidth)

  return (
    <div
      role="separator"
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={narrowestWidth(column)}
      aria-valuemax={widest}
      data-tooltip={start ? undefined : strings.resizeHint}
      className="group flex shrink-0 cursor-ew-resize touch-none justify-center outline-none"
      style={{ width: DIVIDER_WIDTH }}
      onPointerDown={(event) => {
        if (event.button !== 0) return
        event.currentTarget.setPointerCapture(event.pointerId)
        setStart({ x: event.clientX, width })
      }}
      onPointerMove={(event) =>
        start && onResize(Math.min(widthAfterMove(column, start.width, event.clientX - start.x), widest))
      }
      onLostPointerCapture={() => {
        if (start && start.width !== width) onResized(width)
        setStart(null)
      }}
      onDoubleClick={() => onResized(defaultWidth(column))}
      onKeyDown={(event) => {
        const wanted = widthAfterKey(column, width, event.key)
        if (wanted !== null) {
          event.preventDefault()
          onResized(Math.min(wanted, widest))
        }
      }}
    >
      <div
        className={`h-full border-l ${start ? "border-accent" : "border-line group-hover:border-accent"} group-focus-visible:border-l-2 group-focus-visible:border-signature-text`}
      />
    </div>
  )
}
