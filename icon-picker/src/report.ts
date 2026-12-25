import type { ChangeOutcome } from "./bindings/ChangeOutcome"
import type { ChangeReport } from "./bindings/ChangeReport"
import type { ReportedChange } from "./bindings/ReportedChange"
import type { Tone } from "./tones"
import { strings } from "./strings"

const text = strings.report

export type ReportText = { tone: Tone; title: string; lines: string[]; canRetryAsAdmin: boolean }

/** What applying or removing icons did, in words: how many changed, and why each other one didn't. */
export function describeReport(report: ChangeReport): ReportText {
  if (report.result === "declined") {
    return { tone: "warning", title: text.declinedTitle, lines: [text.declined], canRetryAsAdmin: false }
  }
  const { changes, wasElevated } = report
  const applied = changes.filter(({ outcome }) => outcome.result === "applied")
  const removedCount = applied.filter(({ isRemoval }) => isRemoval).length
  const failures = changes.flatMap(failureOf)
  const refused = changes.filter(({ outcome }) => outcome.result === "refused").map(({ name }) => name)

  const counts: [number, (count: number) => string][] = [
    [applied.length - removedCount, text.iconsSet],
    [removedCount, text.iconsRemoved],
    [failures.length, text.failed],
    [refused.length, text.refused],
  ]
  const parts = counts.filter(([count]) => count > 0).map(([count, describe]) => describe(count))
  const refusal = refused.length > 0 ? [wasElevated ? text.refusedAdmin : text.needAdmin, ...refused] : []
  return {
    tone: failures.length > 0 ? "error" : refused.length > 0 ? "warning" : "success",
    title: parts.join(" · ") || text.nothing,
    lines: [...failures, ...refusal, ...(applied.length > 0 ? [text.explorerHint] : [])],
    canRetryAsAdmin: refused.length > 0 && !wasElevated,
  }
}

type Failure = Extract<ChangeOutcome, { result: "failed" }>

/** Why a change failed. */
export const describeFailure = ({ problem, message }: Failure) => (problem === null ? message : text.problems[problem])

const failureOf = ({ name, outcome }: ReportedChange) =>
  outcome.result === "failed" ? [text.failure(name, describeFailure(outcome))] : []
