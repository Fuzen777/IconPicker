import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { ChevronDown } from "lucide-react"
import { parseColor, presetColors } from "./colors"
import { placeInWindow } from "./placement"
import { strings } from "./strings"
import { TextBox } from "./TextBox"

const text = strings.colors

/** Fills an element with a color the user picked, the only kind that isn't a token. */
const colorOf = (backgroundColor: string) => ({ backgroundColor })

type ColorButtonProps = {
  label: string
  color: string
  /** The last ones used, newest first. */
  recentColors: readonly string[]
  onChange: (color: string) => void
}

/** Shows a color, and opens the ways to pick another. */
export function ColorButton({ label, color, recentColors, onChange }: ColorButtonProps) {
  const [isOpen, setIsOpen] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  return (
    <>
      <button
        ref={button}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={isOpen}
        onClick={() => setIsOpen(!isOpen)}
        className="flex h-8 w-fit shrink-0 items-center gap-2 rounded-lg border border-line bg-control pr-2 pl-1.5 font-medium outline-offset-2 hover:border-accent hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-signature-text aria-expanded:border-accent aria-expanded:bg-active"
      >
        <span className="size-5 rounded border border-line-strong" style={colorOf(color)} />
        {label}
        <ChevronDown size={16} aria-hidden className="text-fg-secondary" />
      </button>
      {isOpen && (
        <ColorPanel
          label={label}
          color={color}
          recentColors={recentColors}
          button={button}
          onChange={onChange}
          onClose={() => setIsOpen(false)}
        />
      )}
    </>
  )
}

type ColorPanelProps = ColorButtonProps & { button: React.RefObject<HTMLButtonElement | null>; onClose: () => void }

function ColorPanel({ label, color, recentColors, button, onChange, onClose }: ColorPanelProps) {
  const panel = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState({ left: 0, top: 0 })
  const [typed, setTyped] = useState<string | null>(null)

  useLayoutEffect(() => {
    const box = button.current!.getBoundingClientRect()
    setPlace(placeInWindow(panel.current!, { x: box.left, y: box.bottom + 4 }, box.top - 4))
    panel.current!.focus()
  }, [button])

  useEffect(() => {
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node
      // The button closes it by itself.
      if (!panel.current!.contains(target) && !button.current!.contains(target)) onClose()
    }
    window.addEventListener("pointerdown", onPointerDown, true)
    window.addEventListener("resize", onClose)
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true)
      window.removeEventListener("resize", onClose)
    }
  }, [button, onClose])

  const pick = (color: string) => {
    setTyped(null)
    onChange(color)
  }

  return (
    <div
      ref={panel}
      role="dialog"
      aria-label={label}
      tabIndex={-1}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return
        // Only this closes, not the builder around it.
        event.stopPropagation()
        onClose()
        button.current?.focus()
      }}
      onBlur={(event) => {
        // Tab leads out of it. Nothing takes the focus when the web view's own color window opens.
        if (event.relatedTarget !== null && !event.currentTarget.contains(event.relatedTarget)) onClose()
      }}
      className="fixed z-30 flex w-60 flex-col gap-2 rounded-xl border border-line-strong bg-page p-3 shadow-float outline-none"
      style={place}
    >
      <Swatches title={text.presets} colors={presetColors} current={color} onPick={pick} />
      {recentColors.length > 0 && (
        <Swatches title={text.recent} colors={recentColors} current={color} onPick={pick} />
      )}
      <div className="flex items-center gap-2 border-t border-line pt-3">
        <input
          type="color"
          aria-label={text.any}
          data-tooltip={text.any}
          value={color.toLowerCase()}
          onChange={(event) => pick(event.target.value.toUpperCase())}
          className="color-input h-8 w-14 shrink-0 rounded-lg border border-line outline-offset-2 hover:border-accent focus-visible:outline-2 focus-visible:outline-signature-text"
        />
        <TextBox
          aria-label={text.hex}
          data-tooltip={text.hex}
          maxLength={7}
          value={typed ?? color}
          className="flex-1 font-mono text-xs"
          onChange={(value) => {
            setTyped(value)
            // Three digits can be the start of six, so they only count once done.
            const parsed = value.replace("#", "").length === 6 ? parseColor(value) : null
            if (parsed !== null) onChange(parsed)
          }}
          onKeyDown={(event) => {
            const parsed = event.key === "Enter" ? parseColor(event.currentTarget.value) : null
            if (parsed !== null) pick(parsed)
          }}
          onBlur={(event) => pick(parseColor(event.currentTarget.value) ?? color)}
        />
      </div>
    </div>
  )
}

type SwatchesProps = {
  title: string
  colors: readonly string[]
  current: string
  onPick: (color: string) => void
}

function Swatches({ title, colors, current, onPick }: SwatchesProps) {
  return (
    <section className="flex flex-col gap-1.5">
      <h3 className="text-xs font-medium text-fg-secondary">{title}</h3>
      <div className="grid grid-cols-6 gap-1.5">
        {colors.map((color) => (
          <button
            key={color}
            type="button"
            aria-label={color}
            aria-pressed={color.toUpperCase() === current.toUpperCase()}
            data-tooltip={color}
            onClick={() => onPick(color)}
            className="size-7 rounded-md border border-line-strong ring-accent outline-offset-2 hover:ring-2 focus-visible:outline-2 focus-visible:outline-signature-text aria-pressed:ring-2"
            style={colorOf(color)}
          />
        ))}
      </div>
    </section>
  )
}
