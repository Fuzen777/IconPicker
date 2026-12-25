import type { RowView } from "./bindings/RowView"
import { describeFailure } from "./report"
import type { Tone } from "./tones"
import { strings } from "./strings"

const text = strings.batch.row

/** The line under a row's name: what became of its last change, or where its new icon comes from. */
export function describeRow({ outcome, newIcon, search }: RowView): {
  text: string
  tone: Tone | null
} {
  if (outcome !== null) {
    const { result } = outcome.outcome
    if (result === "applied")
      return { text: outcome.isRemoval ? text.iconRemoved : text.iconSet, tone: "success" }
    if (result === "refused") return { text: text.needsAdmin, tone: "warning" }
    if (result === "failed")
      return { text: text.failed(describeFailure(outcome.outcome)), tone: "error" }
  }
  if (newIcon !== null) return { text: text.from(newIcon.origin), tone: null }
  const searches = { searching: text.searching, searched: text.noIcon, notSearched: text.notSearched }
  return { text: searches[search], tone: null }
}

export const rowName = ({ name, isShortcut }: RowView) => (isShortcut ? text.shortcut(name) : name)
