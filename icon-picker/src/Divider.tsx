import { useState } from "react"
import { DEFAULT_COLUMN_WIDTH, DIVIDER_WIDTH, nearestWidth, widestIn, widthAfterKey } from "./columnWidth"
import { strings } from "./strings"

type DividerProps = {
  /** The column's width as shown. */
  width: number
  viewWidth: number
  onResize: (width: number) => void
  /** The width to keep, once a drag ends or a key is pressed. */
  onResized: (width: number) => void
}

/** The line between Single's column and its picker, which moves by whole recent icons. */
export function Divider({ width, viewWidth, onResize, onResized }: DividerProps) {
  const [start, setStart] = useState<{ x: number; width: number } | null>(null)
  const widest = widestIn(viewWidth)
  const fitting = (wanted: number) => Math.min(nearestWidth(wanted), widest)

  return (
    <div
      role="separator"
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={strings.single.resize}
      aria-valuenow={width}
      aria-valuemin={DEFAULT_COLUMN_WIDTH}
      aria-valuemax={widest}
      data-tooltip={start ? undefined : strings.single.resizeHint}
      className="group flex shrink-0 cursor-ew-resize touch-none justify-center outline-none"
      style={{ width: DIVIDER_WIDTH }}
      onPointerDown={(event) => {
        if (event.button !== 0) return
        event.currentTarget.setPointerCapture(event.pointerId)
        setStart({ x: event.clientX, width })
      }}
      onPointerMove={(event) => start && onResize(fitting(start.width + event.clientX - start.x))}
      onLostPointerCapture={() => {
        if (start && start.width !== width) onResized(width)
        setStart(null)
      }}
      onDoubleClick={() => onResized(DEFAULT_COLUMN_WIDTH)}
      onKeyDown={(event) => {
        const wanted = widthAfterKey(width, event.key)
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
