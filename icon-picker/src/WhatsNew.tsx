import { WhatsNewModal } from "@fuzen/ui/react"
import appIcon from "../src-tauri/icons/icon.png"
import { openWebPage } from "./api"
import type { SettingsView } from "./bindings/SettingsView"
import { changesSince, releasesOf } from "./changelog"
import { strings } from "./strings"

const REPOSITORY = "https://github.com/Fuzen777/IconPicker"

/** What the window shows: what changed since the version before, or every version's changes. */
export type WhatsNewView = "changes" | "history"

type WhatsNewProps = {
  view: WhatsNewView
  settings: SettingsView
  onShow: (view: WhatsNewView) => void
  onClose: () => void
}

export function WhatsNew({ view, settings, onShow, onClose }: WhatsNewProps) {
  const { version, updatedFrom } = settings
  const shared = {
    appName: strings.appName,
    appIcon: <img src={appIcon} alt="" draggable={false} />,
    repoUrl: REPOSITORY,
    currentVersion: version,
    reducedMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    // The app draws every tooltip itself.
    manageTooltips: false,
    onOpenExternal: (address: string) => void openWebPage(address),
    onClose,
  }
  if (view === "history") return <WhatsNewModal {...shared} mode="history" releases={releasesOf(version)} />
  return (
    <WhatsNewModal
      {...shared}
      mode="post-update"
      previousVersion={updatedFrom}
      releases={changesSince(updatedFrom, version)}
      onOpenHistory={() => onShow("history")}
    />
  )
}
