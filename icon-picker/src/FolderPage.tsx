import { useState } from "react"
import { ImageOff } from "lucide-react"
import { changeIcon, currentView } from "./api"
import type { SessionView } from "./bindings/SessionView"
import { Button } from "./Button"
import { CandidateGrid } from "./CandidateGrid"
import { messageOf } from "./errors"
import { PlaceholderPage } from "./PlaceholderPage"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"

const text = strings.folder

/** `candidate` is the change Windows refused, to make again as administrator. */
type Outcome =
  | { result: "changed" }
  | { result: "refused"; candidate: number | null }
  | { result: "failed"; detail: string }

type FolderPageProps = {
  view: SessionView
  selected: number | null
  onSelect: (candidate: number) => void
  onViewChange: (view: SessionView) => void
}

/** Stands in for Single until it is built: the icons found, and setting or removing the folder's own. */
export function FolderPage({ view, selected, onSelect, onViewChange }: FolderPageProps) {
  const [outcome, setOutcome] = useState<Outcome | null>(null)
  const [isBusy, setIsBusy] = useState(false)

  const change = async (candidate: number | null, elevated: boolean) => {
    setIsBusy(true)
    try {
      const changed = await changeIcon(candidate, elevated)
      if (changed.result === "refused") {
        setOutcome({ result: "refused", candidate })
      } else if (changed.result === "failed") {
        setOutcome({ result: "failed", detail: changed.message })
      } else {
        onViewChange(await currentView())
        setOutcome({ result: "changed" })
      }
    } catch (error) {
      setOutcome({ result: "failed", detail: messageOf(error) })
    } finally {
      setIsBusy(false)
    }
  }

  return (
    <div className="flex h-full flex-col">
      <header className="flex flex-col gap-3 border-b border-line px-6 py-4">
        <div className="flex items-center gap-2">
          <div className="min-w-0 flex-1">
            <h1 className="truncate font-semibold" data-tooltip={view.folder ?? undefined}>
              {view.folder}
            </h1>
            <p className="text-xs text-fg-secondary">
              {text.candidateCount(view.candidates.length)}
              {view.icon && ` · ${text.iconKind[view.icon.kind]}`}
            </p>
          </div>
          <Button variant="secondary" disabled={isBusy} onClick={() => void change(null, false)}>
            {text.removeIcon}
          </Button>
          <Button variant="primary" disabled={isBusy || selected === null} onClick={() => void change(selected, false)}>
            {text.setIcon}
          </Button>
        </div>
        {outcome?.result === "changed" && <StatusMessage tone="success" text={text.changed} />}
        {outcome?.result === "failed" && <StatusMessage tone="error" text={text.failed} detail={outcome.detail} />}
        {outcome?.result === "refused" && (
          <StatusMessage tone="warning" text={text.refused}>
            <Button variant="secondary" isLoading={isBusy} onClick={() => void change(outcome.candidate, true)}>
              {text.retryElevated}
            </Button>
          </StatusMessage>
        )}
      </header>
      <div className="min-h-0 flex-1">
        {view.candidates.length > 0 ? (
          <CandidateGrid key={view.generation} view={view} selected={selected} onSelect={onSelect} />
        ) : (
          <PlaceholderPage icon={ImageOff} title={text.noCandidatesTitle} text={text.noCandidates} />
        )}
      </div>
    </div>
  )
}
