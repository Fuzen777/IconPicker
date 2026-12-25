import { Fragment, useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import { Dialog, type DialogContent, type DialogInput } from "./Dialog"

type Request = { id: number; draw: (close: () => void) => ReactNode }

/** Shows a dialog that closes with an answer, and gives the answer. */
export type ShowDialog = <Answer>(draw: (answer: (answer: Answer) => void) => ReactNode) => Promise<Answer>

export type Dialogs = Pick<ReturnType<typeof useDialogs>, "show" | "ask" | "askForText">

/** Shows dialogs one at a time, in the order asked for. */
export function useDialogs(first: DialogContent[]) {
  const [requests, setRequests] = useState<Request[]>(() =>
    first.map((content, index) => ({
      id: -1 - index,
      draw: (close) => <Dialog content={content} onClose={close} />,
    })),
  )
  const lastId = useRef(0)
  const focusedBefore = useRef<Element | null>(null)
  const current = requests.at(0)

  const show: ShowDialog = useCallback(
    <Answer,>(draw: (answer: (answer: Answer) => void) => ReactNode) =>
      new Promise<Answer>((resolve) => {
        focusedBefore.current ??= document.activeElement
        lastId.current += 1
        const request: Request = {
          id: lastId.current,
          draw: (close) =>
            draw((answer) => {
              resolve(answer)
              close()
            }),
        }
        setRequests((waiting) => [...waiting, request])
      }),
    [],
  )

  /** Gives whether the dialog was confirmed, once it closes. */
  const ask = useCallback(
    (content: DialogContent) => show<boolean>((answer) => <Dialog content={content} onClose={answer} />),
    [show],
  )

  /** Gives the text typed, or null when the dialog was cancelled. */
  const askForText = useCallback(
    (content: DialogContent, input: DialogInput) =>
      show<string | null>((answer) => (
        <Dialog
          content={content}
          input={input}
          onClose={(isConfirmed, text = "") => answer(isConfirmed ? text : null)}
        />
      )),
    [show],
  )

  const isOpen = current !== undefined
  useEffect(() => {
    if (isOpen) return
    if (focusedBefore.current instanceof HTMLElement) focusedBefore.current.focus()
    focusedBefore.current = null
  }, [isOpen])

  /** The dialog to draw over the window. */
  const dialog = current && (
    <Fragment key={current.id}>
      {current.draw(() => setRequests((waiting) => waiting.filter((request) => request !== current)))}
    </Fragment>
  )
  return { dialog, show, ask, askForText }
}
