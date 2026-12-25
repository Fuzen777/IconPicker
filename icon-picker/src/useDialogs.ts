import { useCallback, useEffect, useRef, useState } from "react"
import type { DialogContent, DialogInput } from "./Dialog"

type Request = {
  content: DialogContent
  input?: DialogInput
  answer?: (isConfirmed: boolean, text: string) => void
}

export type Dialogs = Pick<ReturnType<typeof useDialogs>, "ask" | "askForText">

/** Shows dialogs one at a time, in the order asked for. */
export function useDialogs(first: DialogContent[]) {
  const [requests, setRequests] = useState<Request[]>(first.map((content) => ({ content })))
  const focusedBefore = useRef<Element | null>(null)
  const current = requests.at(0)

  const add = useCallback((request: Request) => {
    focusedBefore.current ??= document.activeElement
    setRequests((waiting) => [...waiting, request])
  }, [])

  /** Gives whether the dialog was confirmed, once it closes. */
  const ask = useCallback(
    (content: DialogContent) => new Promise<boolean>((answer) => add({ content, answer })),
    [add],
  )

  /** Gives the text typed, or null when the dialog was cancelled. */
  const askForText = useCallback(
    (content: DialogContent, input: DialogInput) =>
      new Promise<string | null>((resolve) =>
        add({ content, input, answer: (isConfirmed, text) => resolve(isConfirmed ? text : null) }),
      ),
    [add],
  )

  const close = useCallback(
    (isConfirmed: boolean, text = "") => {
      current?.answer?.(isConfirmed, text)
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

  return { current, ask, askForText, close }
}
