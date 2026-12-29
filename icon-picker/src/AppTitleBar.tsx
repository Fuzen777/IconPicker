import { type ReactNode, useSyncExternalStore } from "react"
import { ThemeButton, TitleBar } from "@fuzen/ui/tauri/react"
import { AppWindow, ArrowLeft, Folder, House, Palette, Settings, type LucideIcon } from "lucide-react"
import devIcon from "../src-tauri/icons/dev/128x128.png"
import appIcon from "../src-tauri/icons/icon.png"
import type { AppTheme } from "./bindings/AppTheme"
import { IconButton } from "./Button"
import { tabNameOf, tooltipOfFolders } from "./files"
import type { Page } from "./navigation"
import { strings } from "./strings"

export const TITLE_BAR_HEIGHT = 48

const pages: { page: Page; icon: LucideIcon; label: string }[] = [
  { page: "home", icon: House, label: strings.navigation.home },
  { page: "myIcons", icon: Palette, label: strings.navigation.myIcons },
  { page: "patchedApps", icon: AppWindow, label: strings.navigation.patchedApps },
]

/** The width under which the tabs' labels and an open folder's name no longer fit side by side. */
const narrowWindow = window.matchMedia("(max-width: 919px)")

function watchNarrowWindow(changed: () => void) {
  narrowWindow.addEventListener("change", changed)
  return () => narrowWindow.removeEventListener("change", changed)
}

const themeChoices = { System: "auto", Light: "light", Dark: "dark" } as const
const themes = { auto: "System", light: "Light", dark: "Dark" } as const

type AppTitleBarProps = {
  page: Page
  /** What is open: a folder, or several libraries. */
  folders: readonly string[] | null
  canGoBack: boolean
  theme: AppTheme
  /** While a dialog is open, only the window's own buttons work. */
  isInert: boolean
  onBack: () => void
  onNavigate: (page: Page) => void
  onThemeChange: (theme: AppTheme) => void
  updaterButton?: ReactNode
  isDev: boolean
}

export function AppTitleBar(props: AppTitleBarProps) {
  const isNarrow = useSyncExternalStore(watchNarrowWindow, () => narrowWindow.matches)
  const hasIconsOnly = isNarrow && props.folders !== null
  const tab = (page: Page) => ({ isCurrent: page === props.page, onClick: () => props.onNavigate(page) })
  return (
    <TitleBar
      height={TITLE_BAR_HEIGHT}
      left={
        <div data-tauri-drag-region inert={props.isInert} className="flex h-full min-w-0 items-center gap-1 pl-3">
          <IconButton
            icon={ArrowLeft}
            label={strings.navigation.back}
            disabled={!props.canGoBack}
            onClick={props.onBack}
          />
          <div data-tauri-drag-region className="flex shrink-0 items-center gap-2 pr-3 pl-1 font-semibold">
            <img data-tauri-drag-region src={props.isDev ? devIcon : appIcon} alt="" draggable={false} className="size-5" />
            <span data-tauri-drag-region>{strings.appName}</span>
            {props.isDev && <span data-tauri-drag-region className="fui-dev-pill">Dev</span>}
          </div>
          <nav data-tauri-drag-region aria-label={strings.navigation.label} className="flex h-full min-w-0">
            {pages.map(({ page, icon, label }) => (
              <Tab
                key={page}
                icon={icon}
                label={label}
                tooltip={hasIconsOnly ? label : undefined}
                hasIconOnly={hasIconsOnly}
                {...tab(page)}
              />
            ))}
            {props.folders !== null && (
              <Tab
                icon={Folder}
                label={tabNameOf(props.folders)}
                tooltip={tooltipOfFolders(props.folders)}
                {...tab("folder")}
              />
            )}
          </nav>
        </div>
      }
      right={
        <div inert={props.isInert} className="flex items-center gap-1 px-2">
          {props.updaterButton}
          <IconButton
            icon={Settings}
            label={strings.navigation.settings}
            aria-current={props.page === "settings" ? "page" : undefined}
            onClick={() => props.onNavigate("settings")}
          />
          <ThemeButton
            theme={themeChoices[props.theme]}
            onChange={(choice) => props.onThemeChange(themes[choice])}
          />
        </div>
      }
    />
  )
}

type TabProps = {
  icon: LucideIcon
  label: string
  tooltip?: string
  hasIconOnly?: boolean
  isCurrent: boolean
  onClick: () => void
}

function Tab({ icon: Icon, label, tooltip, hasIconOnly = false, isCurrent, onClick }: TabProps) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-current={isCurrent ? "page" : undefined}
      data-tooltip={tooltip}
      onClick={onClick}
      className="relative flex h-full max-w-60 min-w-10 shrink-0 items-center gap-2 px-3 text-fg-secondary -outline-offset-2 last:shrink hover:bg-control hover:text-fg focus-visible:outline-2 focus-visible:outline-signature-text aria-[current]:text-fg aria-[current]:after:absolute aria-[current]:after:inset-x-3 aria-[current]:after:bottom-0 aria-[current]:after:border-b-2 aria-[current]:after:border-accent"
    >
      <Icon size={16} aria-hidden className="shrink-0" />
      {!hasIconOnly && <span className="truncate">{label}</span>}
    </button>
  )
}
