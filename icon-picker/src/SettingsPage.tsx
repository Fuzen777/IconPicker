import { useId, useState, type ReactNode } from "react"
import {
  ChevronDown,
  HardDrive,
  Info,
  LibraryBig,
  Link,
  MousePointerClick,
  RotateCw,
  SunMoon,
  type LucideIcon,
} from "lucide-react"
import { moveData, removeLibrary, restartExplorer } from "./api"
import type { AppTheme } from "./bindings/AppTheme"
import type { IconTarget } from "./bindings/IconTarget"
import type { SettingsView } from "./bindings/SettingsView"
import { Button } from "./Button"
import { Checkbox } from "./Checkbox"
import type { DialogContent } from "./Dialog"
import { messageOf } from "./errors"
import { LibraryList } from "./LibraryList"
import { strings } from "./strings"
import { useLibraries } from "./useLibraries"

const text = strings.settings

type SettingsPageProps = {
  settings: SettingsView
  onThemeChange: (theme: AppTheme) => void
  onIconTargetChange: (iconTarget: IconTarget) => void
  /** Asks for a folder and adds it. */
  onAddLibrary: () => Promise<void>
  ask: (content: DialogContent) => Promise<boolean>
}

export function SettingsPage({ settings, onThemeChange, onIconTargetChange, onAddLibrary, ask }: SettingsPageProps) {
  const [isRestarting, setIsRestarting] = useState(false)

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

  const restart = async () => {
    if (!(await ask({ ...strings.restartExplorerDialog, confirm: text.restart }))) return
    setIsRestarting(true)
    try {
      await restartExplorer()
    } finally {
      setIsRestarting(false)
    }
  }

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="mx-auto flex max-w-[860px] flex-col gap-2">
        <h1 className="mb-1 text-xl font-semibold">{strings.navigation.settings}</h1>
        <SettingCard icon={SunMoon} name={text.theme} description={text.themeDescription}>
          {(names) => <Select {...names} options={text.themes} value={settings.theme} onChange={onThemeChange} />}
        </SettingCard>
        <SettingCard icon={Link} name={text.iconTarget} description={text.iconTargetDescription}>
          {(names) => (
            <Select {...names} options={text.iconTargets} value={settings.iconTarget} onChange={onIconTargetChange} />
          )}
        </SettingCard>
        <SettingCard icon={MousePointerClick} name={text.rightClickEntry} description={text.rightClickEntryDescription}>
          {() => <NotBuilt />}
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
        <SettingCard icon={Info} name={strings.appName} description={text.version(settings.version)} />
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

const NotBuilt = () => <span className="shrink-0 text-xs text-fg-muted">{strings.notAvailable}</span>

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

type SelectProps<Value extends string> = ControlNames & {
  options: Record<Value, string>
  value: Value
  onChange: (value: Value) => void
}

function Select<Value extends string>({ options, value, onChange, ...names }: SelectProps<Value>) {
  return (
    <div className="relative w-[200px] shrink-0">
      <select
        {...names}
        value={value}
        onChange={(event) => onChange(event.target.value as Value)}
        className="h-8 w-full appearance-none rounded-lg border border-line bg-control pr-8 pl-2.5 outline-none hover:bg-control-hover focus:border-accent"
      >
        {Object.entries<string>(options).map(([option, label]) => (
          <option key={option} value={option}>
            {label}
          </option>
        ))}
      </select>
      <ChevronDown
        size={16}
        aria-hidden
        className="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-fg-muted"
      />
    </div>
  )
}
