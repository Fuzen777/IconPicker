import { logError } from "./api"
import { strings } from "./strings"

/** An error in the user's words: Windows' message as it is, or an exception's. */
export const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** Notes an unexpected error in the log. Gives what to tell the user. */
export async function noteError(error: unknown): Promise<string> {
  const details = error instanceof Error ? (error.stack ?? error.message) : String(error)
  try {
    return strings.errorDialog.body(messageOf(error), await logError(details))
  } catch {
    return messageOf(error)
  }
}

/** Calls `report` with every error nothing else handled. Gives a function that stops it. */
export function watchErrors(report: (error: unknown) => void): () => void {
  const onError = (event: ErrorEvent) => {
    // The browser's note that a resize is measured again in the next frame, not a failure.
    if (!event.message.startsWith("ResizeObserver loop")) report(event.error ?? event.message)
  }
  const onRejection = (event: PromiseRejectionEvent) => report(event.reason)
  window.addEventListener("error", onError)
  window.addEventListener("unhandledrejection", onRejection)
  return () => {
    window.removeEventListener("error", onError)
    window.removeEventListener("unhandledrejection", onRejection)
  }
}
