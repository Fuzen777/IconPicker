import type { ReactNode } from "react"
import { Button } from "./Button"
import type { DialogContent } from "./Dialog"
import type { ReportText } from "./report"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"
import { useRestartExplorer } from "./useRestartExplorer"

type ReportMessageProps = {
  report: ReportText
  ask: (content: DialogContent) => Promise<boolean>
  onDismiss: () => void
  /** Other buttons that act on the report. */
  children?: ReactNode
}

/** What became of the last change, with Restart Explorer when Windows can keep showing the old icon. */
export function ReportMessage({ report, ask, onDismiss, children }: ReportMessageProps) {
  const { isRestarting, restart } = useRestartExplorer(ask)
  const { tone, title, lines, canRestartExplorer } = report
  return (
    <StatusMessage tone={tone} title={title} lines={lines} onDismiss={onDismiss}>
      {canRestartExplorer ? (
        <Button variant="secondary" isLoading={isRestarting} onClick={() => void restart()}>
          {strings.settings.restartExplorer}
        </Button>
      ) : (
        children
      )}
    </StatusMessage>
  )
}
