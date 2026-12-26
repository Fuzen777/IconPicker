import { useId, useState, type ReactNode } from "react"
import {
  HardDrive,
  Info,
  LibraryBig,
  Link,
  MousePointerClick,
  RotateCw,
  Sparkles,
  SunMoon,
  type LucideIcon,
} from "lucide-react"
import { moveData, removeLibrary } from "./api"
import type { AppTheme } from "./bindings/AppTheme"
import type { IconTarget } from "./bindings/IconTarget"
import type { SettingsView } from "./bindings/SettingsView"
import { Button, NewDot } from "./Button"
import { Checkbox } from "./Checkbox"
import type { DialogContent } from "./Dialog"
import { messageOf } from "./errors"
import { LibraryList } from "./LibraryList"
import { Select } from "./Select"
import { strings } from "./strings"
import { useLibraries } from "./useLibraries"
import { useRestartExplorer } from "./useRestartExplorer"

const text = strings.settings

const SELECT_WIDTH = "w-[200px] shrink-0"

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
}: SettingsPageProps) {
  const { isRestarting, restart } = useRestartExplorer(ask)

  const { rightClickEntry } = settings

  const { isPortable, canBePortable, dataFolder, otherDataFolder } = settings
  const portableDescription = isPortable
    ? text.portableOn
    : canBePortable
      ? text.portableOff
      : text.portableUnavailable

  const move = async () => {
    const { title, body, confirm } = strings.moveDialog
    if (!(await ask({ title, body: body(otherDataFolder), confirm }))) return
    try {
      await moveData(!isPortable)
    } catch (error) {
      const { title, body } = strings.notMovedDialog
      await ask({ title, body: body(messageOf(error), dataFolder) })
    }
  }

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="mx-auto flex max-w-[860px] flex-col gap-2">
        <h1 className="mb-1 text-xl font-semibold">{strings.navigation.settings}</h1>
        <SettingCard icon={SunMoon} name={text.theme} description={text.themeDescription}>
          {(names) => (
            <Select
              {...names}
              className={SELECT_WIDTH}
              options={optionsOf(text.themes)}
              value={settings.theme}
              onChange={onThemeChange}
            />
          )}
        </SettingCard>
        <SettingCard icon={Link} name={text.iconTarget} description={text.iconTargetDescription}>
          {(names) => (
            <Select
              {...names}
              className={SELECT_WIDTH}
              options={optionsOf(text.iconTargets)}
              value={settings.iconTarget}
              onChange={onIconTargetChange}
            />
          )}
        </SettingCard>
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
          icon={HardDrive}
          name={text.portable}
          description={portableDescription(dataFolder)}
          isClickable={canBePortable || isPortable}
        >
          {(names) => (
            <Checkbox
              {...names}
              checked={isPortable}
              disabled={!canBePortable && !isPortable}
              onChange={() => void move()}
            />
          )}
        </SettingCard>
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
        <SettingCard
          icon={Sparkles}
          name={text.showWhatsNew}
          description={text.showWhatsNewDescription}
          isClickable
        >
          {(names) => (
            <Checkbox
              {...names}
              checked={settings.showsWhatsNew}
              onChange={(event) => onShowsWhatsNewChange(event.target.checked)}
            />
          )}
        </SettingCard>
        <SettingCard
          icon={Info}
          name={strings.appName}
          description={text.version(settings.version)}
        >
          {() => (
            <>
              <Button
                variant="secondary"
                aria-label={hasUnseenChanges ? text.whatsNewUnseen : undefined}
                onClick={onShowWhatsNew}
              >
                {text.whatsNew}
                {hasUnseenChanges && <NewDot className="" />}
              </Button>
            </>
          )}
        </SettingCard>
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
