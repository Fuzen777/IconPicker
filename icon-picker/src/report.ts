import type { ChangeOutcome } from "./bindings/ChangeOutcome"
import type { ChangeReport } from "./bindings/ChangeReport"
import type { ExeIconOutcome } from "./bindings/ExeIconOutcome"
import type { ExeReport } from "./bindings/ExeReport"
import type { ReportedChange } from "./bindings/ReportedChange"
import type { Tone } from "./tones"
import { strings } from "./strings"

const text = strings.report

export type ReportText = {
  tone: Tone
  title: string
  lines: string[]
  canRetryAsAdmin: boolean
  /** Windows can keep showing the old icon until Explorer restarts. */
  canRestartExplorer: boolean
}

const NO_ACTIONS = { canRetryAsAdmin: false, canRestartExplorer: false }

/** What applying or removing icons did, in words: how many changed, and why each other one didn't. */
export function describeReport(report: ChangeReport): ReportText {
  if (report.result === "declined") {
    return { tone: "warning", title: text.declinedTitle, lines: [text.declined], ...NO_ACTIONS }
  }
  if (report.result === "exe") return describeExeReport(report.report)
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
    canRestartExplorer: false,
  }
}

/** What patching or restoring an exe did, in words. */
export function describeExeReport({ name, isRestored, outcome }: ExeReport): ReportText {
  const done = isRestored ? text.exe.restored(name) : text.exe.patched(name)
  switch (outcome.result) {
    case "applied":
      return { ...NO_ACTIONS, tone: "success", title: done, lines: [text.exe.restartHint], canRestartExplorer: true }
    case "notRecorded": {
      const line = isRestored ? text.exe.stillListed : text.exe.notListed
      return { ...NO_ACTIONS, tone: "warning", title: done, lines: [line, outcome.message] }
    }
    case "running":
      return { ...NO_ACTIONS, tone: "warning", title: text.exe.runningTitle(name), lines: [text.exe.running] }
    case "adminDeclined":
      return { ...NO_ACTIONS, tone: "warning", title: text.declinedTitle, lines: [text.exe.declined] }
    default:
      return { ...NO_ACTIONS, tone: "error", title: text.exe.failedTitle(name), lines: [reasonOf(outcome)] }
  }
}

/** Why an exe couldn't be taken off the list. */
export const describeForgetFailure = (name: string, message: string): ReportText => ({
  ...NO_ACTIONS,
  tone: "error",
  title: strings.patchedApps.forgetFailed(name),
  lines: [message],
})

type ExeFailure = Exclude<
  ExeIconOutcome,
  { result: "applied" | "notRecorded" | "running" | "adminDeclined" }
>

const reasonOf = (outcome: ExeFailure) =>
  outcome.result === "failed" ? outcome.message : text.exe.reasons[outcome.result]

type Failure = Extract<ChangeOutcome, { result: "failed" }>

/** Why a change failed. */
export const describeFailure = ({ problem, message }: Failure) => (problem === null ? message : text.problems[problem])

const failureOf = ({ name, outcome }: ReportedChange) =>
  outcome.result === "failed" ? [text.failure(name, describeFailure(outcome))] : []
