import { useEffect, useRef } from "react"
import { WhatsNewModal } from "@fuzen/ui/react"
import devIcon from "../src-tauri/icons/dev/128x128.png"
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
  /** The same from one drawing to the next: another one has the window focus Close again. */
  onClose: () => void
}

export function WhatsNew({ view, settings, onShow, onClose }: WhatsNewProps) {
  const { version, updatedFrom } = settings
  const content = useRef<HTMLDivElement>(null)
  // The window can open under someone typing, whose Space or Enter would press Close, the button it focuses, before they saw
  // a thing. Focusing the dialog instead leaves Escape to close it.
  useEffect(() => {
    const dialog = content.current?.querySelector<HTMLElement>("[role=dialog]")
    if (!dialog) return
    dialog.tabIndex = -1
    dialog.focus({ preventScroll: true })
  }, [view, onClose])
  const shared = {
    appName: settings.isDev ? strings.devAppName : strings.appName,
    appIcon: <img src={settings.isDev ? devIcon : appIcon} alt="" draggable={false} />,
    repoUrl: REPOSITORY,
    currentVersion: version,
    reducedMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    // The app draws every tooltip itself.
    manageTooltips: false,
    onOpenExternal: (address: string) => void openWebPage(address),
    onClose,
  }
  return (
    <div ref={content} className="[&_[role=dialog]]:outline-none">
      {view === "history" ? (
        <WhatsNewModal {...shared} mode="history" releases={releasesOf(version)} />
      ) : (
        <WhatsNewModal
          {...shared}
          mode="post-update"
          previousVersion={updatedFrom}
          releases={changesSince(updatedFrom, version)}
          onOpenHistory={() => onShow("history")}
        />
      )}
    </div>
  )
}
