import { expect, test } from "vitest"
import type { ReportedChange } from "./bindings/ReportedChange"
import { describeReport } from "./report"
import { strings } from "./strings"

const change = (name: string, outcome: ReportedChange["outcome"], isRemoval = false) => ({ name, outcome, isRemoval })
const describe = (changes: ReportedChange[], wasElevated = false) =>
  describeReport({ result: "done", wasElevated, changes })

test("one icon set or removed", () => {
  const hint = [strings.report.explorerHint]
  const set = { tone: "success", title: "Icon set", lines: hint, canRetryAsAdmin: false }
  expect(describe([change("Game", { result: "applied" })])).toEqual(set)
  expect(describe([change("Game", { result: "applied" }, true)]).title).toBe("Icon removed")
  expect(describe([change("Game", { result: "unchanged" })])).toMatchObject({ title: "Nothing to change", lines: [] })
})

test("several results are counted, and each one that failed is named", () => {
  const report = describe([
    change("A", { result: "applied" }),
    change("B", { result: "applied" }),
    change("C", { result: "failed", problem: "noIcon", message: "x" }),
    change("D", { result: "failed", problem: null, message: "The disk is full." }),
    change("E", { result: "refused" }),
  ])
  expect(report.tone).toBe("error")
  expect(report.title).toBe("2 icons set · 2 folders failed · Windows refused 1 folder")
  expect(report.lines.slice(0, 4)).toEqual([
    "C: the file has no readable icon",
    "D: The disk is full.",
    "These folders need admin rights:",
    "E",
  ])
})

test("a refusal offers administrator rights once", () => {
  const refused = [change("Game", { result: "refused" })]
  expect(describe(refused)).toMatchObject({ tone: "warning", canRetryAsAdmin: true })
  expect(describe(refused, true)).toMatchObject({ canRetryAsAdmin: false, lines: [strings.report.refusedAdmin, "Game"] })
  expect(describeReport({ result: "declined" })).toMatchObject({ tone: "warning", canRetryAsAdmin: false })
})
