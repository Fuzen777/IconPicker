import { expect, test } from "vitest"
import { readBackdrops } from "./backdrops"

test("the two last bytes say what an icon is shown on", () => {
  expect(readBackdrops(new Uint8Array([9, 9, 9, 9, 1, 0]).buffer)).toEqual({ inLight: "opposite", inDark: "own" })
  expect(readBackdrops(new Uint8Array([2, 2]).buffer)).toEqual({ inLight: "gray", inDark: "gray" })
  expect(readBackdrops(new Uint8Array([7, 1]).buffer)).toEqual({ inLight: "own", inDark: "opposite" })
})
