import { useEffect, useId } from "react"
import { Button } from "./Button"
import { strings } from "./strings"

export type DialogContent = {
  title: string
  body: string
  /** The confirming action. Without one, the dialog only says something. */
  confirm?: string
  /** Confirming loses something. */
  isDestructive?: boolean
}

type DialogProps = { content: DialogContent; onClose: (isConfirmed: boolean) => void }

/** Covers the window under its title bar. What it covers is made inert by the app, which keeps the focus in here. */
export function Dialog({ content, onClose }: DialogProps) {
  const id = useId()

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose(false)
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [onClose])

  return (
    <div className="absolute inset-x-0 top-12 bottom-0 z-20 flex items-center justify-center bg-scrim p-6">
      <div
        role="alertdialog"
        aria-modal
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-body`}
        className="flex max-h-[85%] w-full max-w-md flex-col gap-3 rounded-xl border border-line-strong bg-page p-5 shadow-float"
      >
        <h2 id={`${id}-title`} className="text-lg font-semibold">
          {content.title}
        </h2>
        <p
          id={`${id}-body`}
          className="min-h-0 overflow-y-auto wrap-anywhere whitespace-pre-line text-fg-secondary select-text"
        >
          {content.body}
        </p>
        <div className="mt-2 flex justify-end gap-2">
          {/* The harmless answer has the focus, so a held Enter can't confirm what it just opened. */}
          <Button autoFocus variant={content.confirm ? "ghost" : "primary"} onClick={() => onClose(false)}>
            {content.confirm ? strings.cancel : strings.ok}
          </Button>
          {content.confirm && (
            <Button variant={content.isDestructive ? "danger" : "primary"} onClick={() => onClose(true)}>
              {content.confirm}
            </Button>
          )}
        </div>
      </div>
    </div>
  )
}
