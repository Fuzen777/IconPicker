import { expect, test } from "vitest"
import type { PatchedAppView } from "./bindings/PatchedAppView"
import { describePatchedApp } from "./patchedAppText"

test("an app says what restoring it gives back", () => {
  const app: PatchedAppView = {
    id: "0123456789ab",
    picture: 1,
    name: "Game",
    path: "C:\\Games\\Game.exe",
    patchedAt: "2026-10-18T09:00:00.1234567+02:00",
    fullCopySize: null,
    state: "patched",
  }
  expect(describePatchedApp(app)).toMatch(/^Patched .*\d.* · original icon saved$/)
  expect(describePatchedApp({ ...app, fullCopySize: 1536 })).toMatch(/ · full copy kept \(1\.5 KB\)$/)
})
