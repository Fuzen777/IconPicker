import { useEffect } from "react"
import { resetDefaultStyle } from "./api"
import { Button } from "./Button"
import { Checkbox } from "./Checkbox"
import { ColorButton } from "./ColorButton"
import { BackgroundSettings, SizeSlider } from "./LookSettings"
import { strings } from "./strings"
import { useBuilder } from "./useBuilder"

const text = strings.builder

/** The look new icons start with. Each change is saved at once. */
export function BuilderDefaults() {
  const { view, change, start, show } = useBuilder("defaults")
  useEffect(() => void start(), [start])
  if (!view) return null
  return (
    <div className="flex flex-col gap-3 border-t border-line pt-3">
      <BackgroundSettings view={view} change={change} />
      <div className="flex min-h-8 flex-wrap items-center gap-x-4 gap-y-2">
        <label className="flex items-center gap-2" data-tooltip={text.automaticIconColorHint}>
          <Checkbox
            checked={!view.isRecolored}
            onChange={(event) => change({ type: "recolor", isOn: !event.target.checked })}
          />
          {text.automaticIconColor}
        </label>
        {view.isRecolored && (
          <ColorButton
            label={text.iconColor}
            color={view.iconColor}
            recentColors={view.recentColors}
            onChange={(color) => change({ type: "iconColor", color })}
          />
        )}
      </div>
      <div className="flex">
        <SizeSlider view={view} change={change} />
      </div>
      <div className="flex justify-end">
        <Button variant="secondary" disabled={!view.isDefaultStyle} onClick={() => void show(resetDefaultStyle)}>
          {strings.settings.resetToDefault}
        </Button>
      </div>
    </div>
  )
}
