import { useCallback, useEffect, useState } from "react"
import { TitleBar } from "@fuzen/ui/tauri/react"
import { changeIcon, currentView, onFileDrag, openPaths, paste } from "./api"
import type { SessionView } from "./bindings/SessionView"
import { Button } from "./Button"
import { CandidateGrid } from "./CandidateGrid"
import { strings } from "./strings"

/** Windows' key code for V, the same wherever the layout puts the letter. */
const V_KEY = 86

/** `retry` is the change Windows refused, to make again as administrator. */
type Message = { text: string; retry?: { candidate: number | null } }

export function App() {
  const [view, setView] = useState<SessionView | null>(null)
  const [selected, setSelected] = useState<number | null>(null)
  const [message, setMessage] = useState<Message | null>(null)
  const [isDraggedOver, setIsDraggedOver] = useState(false)
  const [isBusy, setIsBusy] = useState(false)

  const open = useCallback(async (opening: Promise<SessionView | null>) => {
    setIsBusy(true)
    setMessage({ text: strings.opening })
    try {
      const opened = await opening
      if (opened) {
        setView(opened)
        setSelected(opened.candidates.length > 0 ? 0 : null)
      }
      setMessage(opened ? null : { text: strings.nothingToOpen })
    } catch (error) {
      setMessage({ text: String(error) })
    } finally {
      setIsBusy(false)
    }
  }, [])

  useEffect(() => {
    void currentView().then((current) => current.folder && setView(current))
  }, [])

  useEffect(() => onFileDrag(setIsDraggedOver, (paths) => void open(openPaths(paths))), [open])

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && !event.altKey && !event.shiftKey && event.keyCode === V_KEY && !event.repeat) {
        event.preventDefault()
        void open(paste())
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [open])

  const change = async (candidate: number | null, elevated: boolean) => {
    setIsBusy(true)
    try {
      const outcome = await changeIcon(candidate, elevated)
      if (outcome.result === "applied" || outcome.result === "unchanged") {
        setView(await currentView())
        setMessage({ text: strings.applied })
      } else if (outcome.result === "refused") {
        setMessage({ text: strings.refused, retry: { candidate } })
      } else {
        setMessage({ text: outcome.message })
      }
    } catch (error) {
      setMessage({ text: String(error) })
    } finally {
      setIsBusy(false)
    }
  }

  const retry = message?.retry
  return (
    <div className="flex h-full flex-col">
      <TitleBar height={40} left={<span className="px-3 text-xs text-fg-secondary">{strings.appName}</span>} />
      {view?.folder ? (
        <>
          <div className="flex items-center gap-3 border-t border-line px-3 py-2">
            <div className="min-w-0 flex-1">
              <div className="truncate font-medium">{view.folder}</div>
              <div className="text-xs text-fg-secondary">
                {strings.candidateCount(view.candidates.length)} · {view.icon && strings.iconKind[view.icon.kind]}
              </div>
            </div>
            <Button variant="secondary" disabled={isBusy} onClick={() => void change(null, false)}>
              {strings.removeIcon}
            </Button>
            <Button
              variant="primary"
              disabled={isBusy || selected === null}
              onClick={() => void change(selected, false)}
            >
              {strings.setIcon}
            </Button>
          </div>
          <CandidateGrid key={view.generation} view={view} selected={selected} onSelect={setSelected} />
        </>
      ) : (
        <div className="flex flex-1 flex-col items-center justify-center gap-1">
          <div className="font-semibold">{strings.emptyTitle}</div>
          <div className="text-fg-secondary">{strings.emptyBody}</div>
        </div>
      )}
      {message && (
        <div role="status" className="flex items-center gap-3 border-t border-line bg-surface px-3 py-2">
          <span className="min-w-0 flex-1 select-text">{message.text}</span>
          {retry && (
            <Button variant="secondary" disabled={isBusy} onClick={() => void change(retry.candidate, true)}>
              {strings.retryElevated}
            </Button>
          )}
        </div>
      )}
      {isDraggedOver && (
        <div className="pointer-events-none fixed inset-0 flex items-center justify-center border-2 border-accent bg-page/80 font-semibold">
          {strings.dropHere}
        </div>
      )}
    </div>
  )
}
