import { useCallback, useEffect, useRef, useState } from "react"
import type { DialogContent } from "./Dialog"

type Request = DialogContent & { answer?: (isConfirmed: boolean) => void }

/** Shows dialogs one at a time, in the order asked for. */
export function useDialogs(first: DialogContent[]) {
  const [requests, setRequests] = useState<Request[]>(first)
  const focusedBefore = useRef<Element | null>(null)
  const current = requests.at(0)

  /** Gives whether the dialog was confirmed, once it closes. */
  const ask = useCallback((content: DialogContent) => {
    focusedBefore.current ??= document.activeElement
    return new Promise<boolean>((answer) => setRequests((waiting) => [...waiting, { ...content, answer }]))
  }, [])

  const close = useCallback(
    (isConfirmed: boolean) => {
      current?.answer?.(isConfirmed)
      setRequests((waiting) => waiting.filter((request) => request !== current))
    },
    [current],
  )

  const isOpen = current !== undefined
  useEffect(() => {
    if (isOpen) return
    if (focusedBefore.current instanceof HTMLElement) focusedBefore.current.focus()
    focusedBefore.current = null
  }, [isOpen])

  return { current, ask, close }
}
