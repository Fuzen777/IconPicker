import { expect, test } from "vitest"
import { describeFileSize } from "./fileSize"

test("sizes get a unit and up to three digits", () => {
  const megabyte = 1024 * 1024
  const sizes = [0, 1023, 1024, 1536, 14.26 * 1024, 150.4 * 1024, 1.254 * megabyte, 5 * 1024 * megabyte]
  expect(sizes.map(describeFileSize)).toEqual([
    "0 B",
    "1,023 B",
    "1 KB",
    "1.5 KB",
    "14.3 KB",
    "150 KB",
    "1.25 MB",
    "5 GB",
  ])
})
