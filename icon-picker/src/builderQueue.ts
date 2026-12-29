import type { BuilderChange } from "./bindings/BuilderChange"
import type { BuilderView } from "./bindings/BuilderView"

type Work = {
  /** Gives the builder as it is afterwards. */
  run: () => Promise<BuilderView | null>
  change?: BuilderChange
  resolve: () => void
  reject: (reason: unknown) => void
}

/** One change doing what two in a row do, or null when both have to be made. */
export function joinChanges(first: BuilderChange, second: BuilderChange): BuilderChange | null {
  if (first.type === "pan" && second.type === "pan") {
    return { type: "pan", x: first.x + second.x, y: first.y + second.y }
  }
  const replacesFirst = second.type === first.type && latestCounts.has(second.type)
  return replacesFirst ? second : null
}

/** The changes that set a value a drag or typing goes on changing. */
const latestCounts: ReadonlySet<BuilderChange["type"]> = new Set<BuilderChange["type"]>([
  "name",
  "iconColor",
  "backgroundColor",
  "folderColor",
  "outlineColor",
  "iconSize",
  "fillZoom",
  "outline",
])

/**
 * Makes changes to a builder one at a time, in the order asked for: the app could otherwise do two quick ones the wrong way
 * round. A drag can't get ahead of them, since what still waits is joined. `receive` gets the builder after each, except while
 * the page already shows a later value.
 */
export function createBuilderQueue(
  make: (change: BuilderChange) => Promise<BuilderView>,
  receive: (view: BuilderView) => void,
) {
  const waiting: Work[] = []
  let isWorking = false

  const work = async () => {
    if (isWorking) return
    isWorking = true
    for (let next = waiting.shift(); next; next = waiting.shift()) {
      try {
        const view = await next.run()
        const isOutdated = waiting.some(({ change }) => change !== undefined && latestCounts.has(change.type))
        if (view !== null && !isOutdated) receive(view)
        next.resolve()
      } catch (error) {
        next.reject(error)
      }
    }
    isWorking = false
  }

  const add = (run: Work["run"], change?: BuilderChange) =>
    new Promise<void>((resolve, reject) => {
      waiting.push({ run, change, resolve, reject })
      void work()
    })

  return {
    /** Does something else to the builder, in its turn. */
    run: (run: Work["run"]) => add(run),
    change: (change: BuilderChange): Promise<void> => {
      const last = waiting.at(-1)
      const joined = last?.change ? joinChanges(last.change, change) : null
      if (joined === null) return add(() => make(change), change)
      last!.change = joined
      last!.run = () => make(joined)
      return Promise.resolve()
    },
  }
}
