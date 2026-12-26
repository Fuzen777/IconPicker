import { expect, test } from "vitest"
import { changesSince, releasesOf } from "./changelog"

test("the changelog is the repository's", () => {
  expect(releasesOf("0.4.0")[0]).toMatchObject({ version: "0.4.0", date: "2026-12-21" })
  expect(releasesOf("0.0.1")).toEqual([])
})

test("changes are those since the version updated from", () => {
  expect(changesSince("0.3.9", "0.4.0").map(({ version }) => version)).toEqual(["0.4.0"])
  expect(changesSince("0.4.0", "0.4.0")).toEqual([])
  // Nothing on the first run, nor after going back to an older version.
  expect(changesSince(null, "0.4.0")).toEqual([])
  expect(changesSince("0.4.0", "0.0.7")).toEqual([])
})
