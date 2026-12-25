import { expect, test } from "vitest"
import { createNotchCounter } from "./wheel"

test("a touchpad's small moves add up to a notch, and turning back starts over", () => {
  const count = createNotchCounter()
  expect(count(120)).toBe(1)
  expect(count(-240)).toBe(-2)
  expect(count(50)).toBe(0)
  expect(count(50)).toBe(0)
  expect(count(50)).toBe(1)
  expect(count(-100)).toBe(0)
  expect(count(-20)).toBe(-1)
})
