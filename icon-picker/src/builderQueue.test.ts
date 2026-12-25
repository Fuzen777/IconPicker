import { expect, test } from "vitest"
import type { BuilderChange } from "./bindings/BuilderChange"
import type { BuilderView } from "./bindings/BuilderView"
import { createBuilderQueue, joinChanges } from "./builderQueue"

const size = (percent: number): BuilderChange => ({ type: "iconSize", percent })
const viewOf = (look: number) => ({ look }) as BuilderView

/** Changes that end only when the test says so. */
function createSlowApp() {
  const made: BuilderChange[] = []
  const received: number[] = []
  const endings: (() => void)[] = []
  const queue = createBuilderQueue(
    (change) => {
      made.push(change)
      const look = made.length
      return new Promise((resolve) => endings.push(() => resolve(viewOf(look))))
    },
    (view) => received.push(view.look),
  )
  const endNext = async () => {
    endings.shift()!()
    await new Promise((resolve) => setTimeout(resolve))
  }
  return { queue, made, received, endNext }
}

test("moves add up, a newer value replaces the one waiting, and the rest stays apart", () => {
  expect(joinChanges({ type: "pan", x: 1, y: 2 }, { type: "pan", x: 3, y: -1 })).toEqual({ type: "pan", x: 4, y: 1 })
  expect(joinChanges(size(50), size(60))).toEqual(size(60))
  expect(joinChanges({ type: "nudgeSize", steps: 1 }, { type: "nudgeSize", steps: 1 })).toBeNull()
  expect(joinChanges(size(50), { type: "outline", percent: 2 })).toBeNull()
})

test("changes are made one at a time, and a drag's in-between values are skipped", async () => {
  const { queue, made, received, endNext } = createSlowApp()
  void queue.change(size(50))
  void queue.change(size(51))
  void queue.change(size(52))
  expect(made).toEqual([size(50)])

  await endNext()
  expect(made).toEqual([size(50), size(52)])
  // The page already shows 52, so the answer to 50 would make the slider jump back.
  expect(received).toEqual([])
  await endNext()
  expect(received).toEqual([2])
})

test("a failed change reports its error and lets the next one through", async () => {
  const received: number[] = []
  const queue = createBuilderQueue(
    (change) => (change.type === "resetSize" ? Promise.reject(new Error("no")) : Promise.resolve(viewOf(7))),
    (view) => received.push(view.look),
  )
  const failed = queue.change({ type: "resetSize" })
  const next = queue.change({ type: "centerFill" })
  await expect(failed).rejects.toThrow("no")
  await next
  expect(received).toEqual([7])
})
