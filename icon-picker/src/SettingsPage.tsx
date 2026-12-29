import { useId, useState, type ReactNode } from "react"
import {
  DataLocationRow,
  WhatsNewAboutCard,
  type AboutUpdaterProps,
} from "@fuzen/ui/react"
import {
  ChevronDown,
  ChevronUp,
  FileImage,
  LibraryBig,
  Link,
  MousePointerClick,
  Palette,
  RotateCw,
  SunMoon,
  type LucideIcon,
} from "lucide-react"
import appIcon from "../src-tauri/icons/icon.png"
import { removeLibrary } from "./api"
import type { AppTheme } from "./bindings/AppTheme"
import type { IconTarget } from "./bindings/IconTarget"
import type { SettingsView } from "./bindings/SettingsView"
import { BuilderDefaults } from "./BuilderDefaults"
import { FileTypes } from "./FileTypes"
import { Button, IconButton } from "./Button"
import { Checkbox } from "./Checkbox"
import type { DialogContent } from "./Dialog"
import { LibraryList } from "./LibraryList"
import { SegmentedControl } from "./SegmentedControl"
import { strings } from "./strings"
import { useLibraries } from "./useLibraries"
import { useRestartExplorer } from "./useRestartExplorer"

const text = strings.settings

function optionsOf<Value extends string>(labels: Record<Value, string>) {
  return Object.entries<string>(labels).map(([value, label]) => ({ value: value as Value, label }))
}

type SettingsPageProps = {
  settings: SettingsView
  onThemeChange: (theme: AppTheme) => void
  onIconTargetChange: (iconTarget: IconTarget) => void
  onRightClickEntryChange: (isOn: boolean) => void
  onShowsWhatsNewChange: (shows: boolean) => void
  /** Asks for a folder and adds it. */
  onAddLibrary: () => Promise<void>
  ask: (content: DialogContent) => Promise<boolean>
  /** The last update's changes weren't seen yet. */
  hasUnseenChanges: boolean
  onShowWhatsNew: () => void
  onOpenDataFolder: () => void
  onMoveData: (toLocal: boolean) => Promise<void>
  dataMoveError: string | null
  updater?: AboutUpdaterProps
}

export function SettingsPage({
  settings,
  onThemeChange,
  onIconTargetChange,
  onRightClickEntryChange,
  onShowsWhatsNewChange,
  onAddLibrary,
  ask,
  hasUnseenChanges,
  onShowWhatsNew,
  onOpenDataFolder,
  onMoveData,
  dataMoveError,
  updater,
}: SettingsPageProps) {
  const { isRestarting, restart } = useRestartExplorer(ask)

  const { rightClickEntry } = settings
  const { isPortable, canBePortable, dataFolder, otherDataFolder } = settings

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="mx-auto flex max-w-[860px] flex-col gap-2">
        <h1 className="mb-1 text-xl font-semibold">{strings.navigation.settings}</h1>
        <SettingCard icon={SunMoon} name={text.theme} description={text.themeDescription}>
          {(names) => (
            <SegmentedControl
              label={text.theme}
              aria-describedby={names["aria-describedby"]}
              options={optionsOf(text.themes)}
              value={settings.theme}
              onChange={onThemeChange}
            />
          )}
        </SettingCard>
        <SettingCard icon={Link} name={text.iconTarget} description={text.iconTargetDescription}>
          {(names) => (
            <SegmentedControl
              label={text.iconTarget}
              aria-describedby={names["aria-describedby"]}
              options={optionsOf(text.iconTargets)}
              value={settings.iconTarget}
              onChange={onIconTargetChange}
            />
          )}
        </SettingCard>
        <BuilderDefaultsCard />
        <SettingCard
          icon={MousePointerClick}
          name={text.rightClickEntry}
          description={
            rightClickEntry.state === "elsewhere"
              ? text.rightClickEntryElsewhere(rightClickEntry.program)
              : text.rightClickEntryDescription
          }
          isClickable
        >
          {(names) => (
            <>
              {rightClickEntry.state === "elsewhere" && (
                <Button
                  variant="secondary"
                  aria-describedby={names["aria-describedby"]}
                  onClick={() => onRightClickEntryChange(true)}
                >
                  {text.useThisCopy}
                </Button>
              )}
              <Checkbox
                {...names}
                checked={rightClickEntry.state !== "off"}
                onChange={(event) => onRightClickEntryChange(event.target.checked)}
              />
            </>
          )}
        </SettingCard>
        <SettingCard
          icon={FileImage}
          name={text.fileTypes}
          description={text.fileTypesDescription}
          details={<FileTypes appName={settings.isDev ? strings.devAppName : strings.appName} />}
        />
        <LibrariesCard onAdd={onAddLibrary} />
        <SettingCard icon={RotateCw} name={text.restartExplorer} description={text.restartExplorerDescription}>
          {(names) => (
            <Button
              variant="secondary"
              aria-describedby={names["aria-describedby"]}
              isLoading={isRestarting}
              onClick={() => void restart()}
            >
              {text.restart}
            </Button>
          )}
        </SettingCard>
        <div className="mt-1 flex flex-col gap-2">
          <WhatsNewAboutCard
            appName={settings.isDev ? strings.devAppName : strings.appName}
            appIcon={<img src={appIcon} alt="" draggable={false} className="size-8 rounded-md" />}
            version={settings.version}
            autoOpen={settings.showsWhatsNew}
            hasUnseen={hasUnseenChanges}
            onOpenWhatsNew={onShowWhatsNew}
            onToggleAutoOpen={onShowsWhatsNewChange}
            updater={updater}
          />
          <DataLocationRow
            state={{
              dataLocation: isPortable ? "local" : "appdata",
              canUseLocalData: canBePortable,
              dataFolder,
              otherDataFolder,
            }}
            error={dataMoveError}
            onOpenFolder={onOpenDataFolder}
            onMoveData={onMoveData}
          />
        </div>
      </div>
    </div>
  )
}

function LibrariesCard({ onAdd }: { onAdd: () => Promise<void> }) {
  const [isAdding, setIsAdding] = useState(false)
  const { libraries, reload } = useLibraries()

  const add = async () => {
    setIsAdding(true)
    try {
      await onAdd()
      await reload()
    } finally {
      setIsAdding(false)
    }
  }

  return (
    <SettingCard
      icon={LibraryBig}
      name={text.libraries}
      description={text.librariesDescription}
      details={
        libraries && (
          <LibraryList
            libraries={libraries}
            action={strings.libraries.remove}
            onAct={(library) => void removeLibrary(library).finally(reload)}
          />
        )
      }
    >
      {(names) => (
        <Button
          variant="secondary"
          aria-describedby={names["aria-describedby"]}
          isLoading={isAdding}
          onClick={() => void add()}
        >
          {strings.libraries.add}
        </Button>
      )}
    </SettingCard>
  )
}

/** Opens to show the look new icons start with. */
function BuilderDefaultsCard() {
  const [isOpen, setIsOpen] = useState(false)
  return (
    <SettingCard
      icon={Palette}
      name={text.builderDefaults}
      description={text.builderDefaultsDescription}
      details={isOpen && <BuilderDefaults />}
    >
      {(names) => (
        <IconButton
          icon={isOpen ? ChevronUp : ChevronDown}
          label={isOpen ? text.hideOptions : text.showOptions}
          aria-expanded={isOpen}
          aria-describedby={names["aria-labelledby"]}
          onClick={() => setIsOpen(!isOpen)}
        />
      )}
    </SettingCard>
  )
}

type ControlNames = { "aria-labelledby": string; "aria-describedby": string }

type SettingCardProps = {
  icon: LucideIcon
  name: string
  description: string
  /** Makes the whole card work its control, for a checkbox. */
  isClickable?: boolean
  /** What shows under the setting, across the card. */
  details?: ReactNode
  children?: (names: ControlNames) => ReactNode
}

function SettingCard({ icon: Icon, name, description, isClickable = false, details, children }: SettingCardProps) {
  const id = useId()
  const Card = isClickable ? "label" : "div"
  return (
    <Card
      className={`flex flex-col gap-3 rounded-xl border border-line bg-card px-4 py-3 ${isClickable ? "hover:bg-control" : ""}`}
    >
      <div className="flex items-center gap-3.5">
        <Icon size={20} strokeWidth={1.75} aria-hidden className="shrink-0 text-fg-secondary" />
        <div className="min-w-0 flex-1">
          <div id={`${id}-name`} className="font-medium">
            {name}
          </div>
          <div id={`${id}-description`} className="text-xs wrap-anywhere text-fg-secondary">
            {description}
          </div>
        </div>
        {children?.({
          "aria-labelledby": `${id}-name`,
          "aria-describedby": `${id}-description`,
        })}
      </div>
      {details}
    </Card>
  )
}
