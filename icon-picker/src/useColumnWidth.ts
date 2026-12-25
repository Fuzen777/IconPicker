import { useRef, useState } from "react"
import { widestIn, type ResizableColumn } from "./columnWidth"
import { useElementSize } from "./useElementSize"

/** A resizable column's width in its view, which `view` goes on, and what its divider needs. */
export function useColumnWidth(column: ResizableColumn, savedWidth: number, onSave: (width: number) => void) {
  const [draggedWidth, setDraggedWidth] = useState<number | null>(null)
  const view = useRef<HTMLDivElement>(null)
  const { width: viewWidth } = useElementSize(view)
  // A narrow window makes the column narrower only for as long as it lasts.
  const width = Math.min(draggedWidth ?? savedWidth, widestIn(column, viewWidth))
  const onResized = (width: number) => {
    setDraggedWidth(null)
    onSave(width)
  }
  return {
    view,
    divider: { column, width, viewWidth, onResize: setDraggedWidth, onResized },
  }
}
