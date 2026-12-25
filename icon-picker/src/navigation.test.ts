import { expect, test } from "vitest"
import { goBack, goTo, goToNewFolder, startAt } from "./navigation"

test("back returns through the pages visited", () => {
  const there = goTo(goTo(startAt("home"), "myIcons"), "settings")
  expect(goBack(there)).toEqual(goTo(startAt("home"), "myIcons"))
  expect(goBack(goBack(goBack(there)))).toEqual(startAt("home"))
})

test("the page already shown isn't visited again", () => {
  expect(goTo(startAt("home"), "home")).toEqual(startAt("home"))
})

test("back never returns to a replaced folder", () => {
  const inFolder = goToNewFolder(startAt("home"))
  expect(inFolder).toEqual({ page: "folder", previous: ["home"] })
  expect(goToNewFolder(inFolder)).toEqual(inFolder)

  const elsewhere = goTo(inFolder, "settings")
  expect(goToNewFolder(elsewhere)).toEqual({ page: "folder", previous: ["home", "settings"] })
  expect(goToNewFolder(goTo(inFolder, "home"))).toEqual({ page: "folder", previous: ["home"] })
})
