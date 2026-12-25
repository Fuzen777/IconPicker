import { Fragment, useEffect, useLayoutEffect, useRef, useState } from "react"
import { flushSync } from "react-dom"
import type { LucideIcon } from "lucide-react"
import { placeInWindow } from "./placement"

export type MenuItem = {
  icon: LucideIcon
  label: string
  onPick: () => void
  /** A line sets it and those after it apart. */
  startsGroup?: boolean
  /** It loses something. */
  isDestructive?: boolean
}
export type OpenMenu = { x: number; y: number; items: MenuItem[] }

/** A menu at the pointer, kept inside the window. It closes on Escape, on a pick, and on anything done elsewhere. */
export function ContextMenu({ menu, onClose }: { menu: OpenMenu; onClose: () => void }) {
  const element = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState({ left: menu.x, top: menu.y })

  useLayoutEffect(() => {
    setPlace(placeInWindow(element.current!, menu))
  }, [menu])

  useEffect(() => {
    const focusedBefore = document.activeElement
    element.current!.querySelector("button")!.focus()
    const onPointerDown = (event: PointerEvent) => {
      if (!element.current!.contains(event.target as Node)) onClose()
    }
    window.addEventListener("pointerdown", onPointerDown, true)
    window.addEventListener("wheel", onClose)
    window.addEventListener("resize", onClose)
    window.addEventListener("blur", onClose)
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true)
      window.removeEventListener("wheel", onClose)
      window.removeEventListener("resize", onClose)
      window.removeEventListener("blur", onClose)
      if (focusedBefore instanceof HTMLElement) focusedBefore.focus()
    }
  }, [menu, onClose])

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault()
      onClose()
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const items = [...element.current!.querySelectorAll("button")]
      const step = event.key === "ArrowDown" ? 1 : -1
      const next = items.indexOf(document.activeElement as HTMLButtonElement) + step
      items.at(next % items.length)!.focus()
    }
  }

  return (
    <div
      ref={element}
      role="menu"
      onKeyDown={onKeyDown}
      className="fixed z-30 flex min-w-48 flex-col rounded-md border border-line-strong bg-page p-1 shadow-float"
      style={place}
    >
      {menu.items.map(({ icon: Icon, label, onPick, startsGroup, isDestructive }) => (
        <Fragment key={label}>
          {startsGroup && <div role="separator" className="my-1 border-t border-line" />}
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              // Closed first, so what it opens gives the focus back to where it was.
              flushSync(onClose)
              onPick()
            }}
            className={`flex h-8 items-center gap-2.5 rounded px-2.5 text-left outline-none hover:bg-control focus-visible:bg-control ${isDestructive ? "text-danger" : ""}`}
          >
            <Icon size={16} aria-hidden className={isDestructive ? "" : "text-fg-secondary"} />
            {label}
          </button>
        </Fragment>
      ))}
    </div>
  )
}
