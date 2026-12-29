import { useEffect, useRef, useState } from "react"
import { drawPreviews, drawQuickPreview } from "./api"
import { backdropAttributes, OWN_BACKDROPS, readBackdrops } from "./backdrops"
import type { Backdrops } from "./bindings/Backdrops"
import type { BuilderView } from "./bindings/BuilderView"
import { strings } from "./strings"
import type { Builder } from "./useBuilder"
import { useWheel } from "./wheel"

const LARGE_SIZE = 256
const SMALL_SIZES = [48, 32, 16]
const SIZES = [LARGE_SIZE, ...SMALL_SIZES]
/** A shape's side in the large preview, which leaves a margin around it. */
const SHAPE_SHARE = 236 / 256

/** How long changes must pause before everything is drawn again. The wheel's notches come further apart. */
const PAUSE = 150
const WHEEL_PAUSE = 300

/** Pixels as the app sends them, on every canvas of their size. */
function paint(root: HTMLElement, sizes: readonly number[], pixels: ArrayBuffer) {
  let start = 0
  for (const size of sizes) {
    const length = size * size * 4
    const picture = new ImageData(new Uint8ClampedArray(pixels, start, length), size)
    for (const canvas of root.querySelectorAll<HTMLCanvasElement>(`canvas[width="${size}"]`)) {
      canvas.getContext("2d")!.putImageData(picture, 0, 0)
    }
    start += length
  }
}

type BuilderPreviewProps = {
  builder: Builder
  view: BuilderView
  /** There is little room, so the large preview shrinks. */
  isSmall: boolean
  /** The small previews are beside the large one rather than under it. */
  isWide: boolean
}

/** The icon as it is, large, then small on light and on dark. A glyph covering its shape or on a folder is
 * moved and resized right on it. */
export function BuilderPreview({ builder, view, isSmall, isWide }: BuilderPreviewProps) {
  const root = useRef<HTMLDivElement>(null)
  const large = useRef<HTMLDivElement>(null)
  const { place, change, refresh } = builder
  const { id, look, source, isFilled } = view
  /** The icon the previews show, and the look it had. */
  const [drawn, setDrawn] = useState<{ id: number; look: number } | null>(null)

  /** What the large preview is shown on, so its edge can be seen. */
  const [backdrops, setBackdrops] = useState(OWN_BACKDROPS)
  const showOn = (next: Backdrops) =>
    setBackdrops((shown) => (shown.inLight === next.inLight && shown.inDark === next.inDark ? shown : next))

  // While the pointer moves the glyph, only the large preview follows, one drawing at a time.
  const motion = useRef<"none" | "drag" | "wheel">("none")
  const [endedDrags, setEndedDrags] = useState(0)
  const isDrawing = useRef(false)
  const isDrawingDue = useRef(false)
  const latestLook = useRef(look)

  useEffect(() => {
    latestLook.current = look
    if (source === null) return

    const drawAll = async () => {
      motion.current = "none"
      const pixels = await drawPreviews(place, look)
      if (latestLook.current !== look) return
      if (pixels.byteLength === 0) {
        // Nothing to draw, which the builder now says.
        setDrawn(null)
        await refresh()
      } else if (root.current) {
        paint(root.current, SIZES, pixels)
        showOn(readBackdrops(pixels))
        setDrawn({ id, look })
      }
    }
    const drawLarge = async () => {
      isDrawingDue.current = true
      if (isDrawing.current) return
      isDrawing.current = true
      try {
        while (isDrawingDue.current) {
          isDrawingDue.current = false
          const pixels = await drawQuickPreview(place)
          if (motion.current !== "none" && pixels.byteLength > 0 && root.current) {
            paint(root.current, [LARGE_SIZE], pixels)
            showOn(readBackdrops(pixels))
          }
        }
      } finally {
        isDrawing.current = false
      }
    }

    if (motion.current !== "none") void drawLarge()
    if (motion.current === "drag") return
    const timer = setTimeout(() => void drawAll(), motion.current === "wheel" ? WHEEL_PAUSE : PAUSE)
    return () => clearTimeout(timer)
  }, [place, refresh, id, look, source, endedDrags])

  useWheel(large, (steps, event) => {
    if (source === null) return
    if (!isFilled) return change({ type: "nudgeSize", steps })
    if (motion.current === "none") motion.current = "wheel"
    const box = large.current!.querySelector("canvas")!.getBoundingClientRect()
    const side = box.width * SHAPE_SHARE
    change({
      type: "zoomAt",
      steps,
      x: (event.clientX - box.left - box.width / 2) / side,
      y: (event.clientY - box.top - box.height / 2) / side,
    })
  })

  const canMove = source !== null && view.canMove
  const [dragged, setDragged] = useState<{ x: number; y: number } | null>(null)
  const move = (event: React.PointerEvent) => {
    if (dragged === null) return
    const side = large.current!.querySelector("canvas")!.getBoundingClientRect().width * SHAPE_SHARE
    motion.current = "drag"
    change({ type: "pan", x: (event.clientX - dragged.x) / side, y: (event.clientY - dragged.y) / side })
    setDragged({ x: event.clientX, y: event.clientY })
  }
  const endDrag = () => {
    if (dragged === null) return
    setDragged(null)
    motion.current = "none"
    setEndedDrags(endedDrags + 1)
  }

  const hint = isFilled ? strings.builder.previewHint : strings.builder.folderPreviewHint
  const isDrawn = source !== null && drawn?.id === id
  const hiddenUntilDrawn = isDrawn ? "" : "invisible"
  const strip = (backdrop: string) => (
    <div className={`flex items-center justify-center gap-4 rounded-lg border border-line p-3 ${backdrop}`}>
      {SMALL_SIZES.map((size) => (
        <canvas key={size} width={size} height={size} className={`shrink-0 ${hiddenUntilDrawn}`} />
      ))}
    </div>
  )

  return (
    <div
      ref={root}
      data-drawn-look={isDrawn ? drawn.look : undefined}
      className={`grid shrink-0 gap-3 ${isWide ? "w-fit grid-cols-[auto_auto]" : "w-52 content-start"}`}
    >
      <div
        ref={large}
        role="img"
        aria-label={strings.builder.preview}
        data-tooltip={canMove && dragged === null ? hint : undefined}
        {...backdropAttributes(isDrawn ? backdrops : OWN_BACKDROPS)}
        className={`icon-box relative flex shrink-0 touch-none items-center justify-center rounded-lg border border-line ${isWide ? "row-span-2 w-32" : ""} ${isSmall ? "h-32" : "h-52"} ${canMove ? "cursor-move" : ""}`}
        onPointerDown={(event) => {
          if (!canMove || event.button !== 0) return
          event.currentTarget.setPointerCapture(event.pointerId)
          setDragged({ x: event.clientX, y: event.clientY })
        }}
        onPointerMove={move}
        onLostPointerCapture={endDrag}
        onDoubleClick={() => canMove && change({ type: "center" })}
        onContextMenu={(event) => {
          event.preventDefault()
          if (source !== null) change({ type: isFilled ? "center" : "resetSize" })
        }}
      >
        <canvas
          width={LARGE_SIZE}
          height={LARGE_SIZE}
          className={`${isSmall ? "size-28" : "size-48"} ${hiddenUntilDrawn}`}
        />
        {source === null && (
          <p className="absolute inset-3 flex items-center justify-center text-center text-fg-secondary">
            {strings.builder.empty}
          </p>
        )}
      </div>
      {strip("bg-backdrop-light")}
      {strip("bg-backdrop-dark")}
    </div>
  )
}
