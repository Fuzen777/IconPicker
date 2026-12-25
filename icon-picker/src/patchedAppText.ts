import type { PatchedAppView } from "./bindings/PatchedAppView"
import { describeFileSize } from "./fileSize"
import { strings } from "./strings"

const text = strings.patchedApps

/** As Windows writes dates. */
const dates = new Intl.DateTimeFormat(undefined, { dateStyle: "short", timeStyle: "short" })

/** When an exe was patched, and what restoring it gives back. */
export function describePatchedApp({ patchedAt, fullCopySize }: PatchedAppView): string {
  const kept = fullCopySize === null ? text.iconSaved : text.copyKept(describeFileSize(fullCopySize))
  return text.details(dates.format(new Date(patchedAt)), kept)
}
