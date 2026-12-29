import type { ReactNode } from "react"
import type { BuilderView } from "./bindings/BuilderView"
import type { IconShape } from "./bindings/IconShape"
import { Button } from "./Button"
import { Checkbox } from "./Checkbox"
import { ColorButton } from "./ColorButton"
import { Slider } from "./Slider"
import { strings } from "./strings"
import type { Builder } from "./useBuilder"

const text = strings.builder

type StyleSettingsProps = { view: BuilderView; change: Builder["change"] }

/** The shape behind the glyph with its color, and for all but the folder its outline and whether the glyph covers it. */
export function BackgroundSettings({ view, change }: StyleSettingsProps) {
  const { recentColors } = view
  return (
    <>
      <ShapeChoice shape={view.shape} onChange={(shape) => change({ type: "shape", shape })} />
      {view.shape === "Folder" && (
        <div className="flex flex-wrap items-center gap-2">
          <ColorButton
            label={text.folderColor}
            color={view.folderColor}
            recentColors={recentColors}
            onChange={(color) => change({ type: "folderColor", color })}
          />
          {view.isFolderColored && (
            <Button variant="ghost" onClick={() => change({ type: "folderColor", color: null })}>
              {text.backToYellow}
            </Button>
          )}
        </div>
      )}
      {view.usesBackgroundColor && (
        <>
          <ColorButton
            label={text.backgroundColor}
            color={view.backgroundColor}
            recentColors={recentColors}
            onChange={(color) => change({ type: "backgroundColor", color })}
          />
          <label className="flex h-8 w-fit items-center gap-2" data-tooltip={text.fillShapeHint}>
            <Checkbox
              checked={view.isFillShape}
              onChange={(event) => change({ type: "fillShape", isOn: event.target.checked })}
            />
            {text.fillShape}
          </label>
          <div className="flex flex-wrap items-end gap-x-3 gap-y-2">
            <Slider
              label={text.outline}
              value={view.outline}
              minimum={0}
              maximum={10}
              step={0.5}
              onChange={(percent) => change({ type: "outline", percent })}
              onNudge={(steps) => change({ type: "nudgeOutline", steps })}
              onReset={() => change({ type: "resetOutline" })}
            />
            {view.outline > 0 && (
              <ColorButton
                label={text.outlineColor}
                color={view.outlineColor}
                recentColors={recentColors}
                onChange={(color) => change({ type: "outlineColor", color })}
              />
            )}
          </div>
        </>
      )}
    </>
  )
}

/** How large the glyph is, or its zoom when it covers the shape. */
export function SizeSlider({ view, change }: StyleSettingsProps) {
  return (
    <Slider
      key={view.isFilled ? "zoom" : "size"}
      label={view.isFilled ? text.zoom : text.iconSize}
      value={view.isFilled ? view.fillZoom : view.iconSize}
      minimum={view.isFilled ? 100 : view.minimumIconSize}
      maximum={view.isFilled ? 300 : 100}
      step={1}
      onChange={(percent) => change({ type: view.isFilled ? "fillZoom" : "iconSize", percent })}
      onNudge={(steps) => change({ type: "nudgeSize", steps })}
      onReset={() => change({ type: "resetSize" })}
    />
  )
}

/** Each shape drawn as it looks. */
const shapes: { shape: IconShape; picture: ReactNode }[] = [
  { shape: "None", picture: <span className="size-6 rounded border-2 border-dashed border-current" /> },
  { shape: "Square", picture: <span className="size-6 bg-current" /> },
  { shape: "Rounded", picture: <span className="size-6 rounded-md bg-current" /> },
  { shape: "Circle", picture: <span className="size-6 rounded-full bg-current" /> },
  {
    shape: "Folder",
    picture: (
      <svg viewBox="0 0 26 22" aria-hidden className="w-6.5 fill-current">
        <path opacity={0.55} d="M0 2C0 .9.9 0 2 0h7l3 3h12c1.1 0 2 .9 2 2v5H0Z" />
        <path d="M0 9c0-1.1.9-2 2-2h22c1.1 0 2 .9 2 2v11c0 1.1-.9 2-2 2H2c-1.1 0-2-.9-2-2Z" />
      </svg>
    ),
  },
]

function ShapeChoice({ shape, onChange }: { shape: IconShape; onChange: (shape: IconShape) => void }) {
  return (
    <div role="group" aria-label={text.shape} className="flex gap-2">
      {shapes.map((option) => (
        <button
          key={option.shape}
          type="button"
          aria-label={text.shapes[option.shape]}
          aria-pressed={option.shape === shape}
          data-tooltip={text.shapes[option.shape]}
          onClick={() => onChange(option.shape)}
          className="flex size-11 items-center justify-center rounded-lg border border-line bg-card text-fg-secondary ring-accent outline-offset-1 hover:ring-2 focus-visible:outline-2 focus-visible:outline-signature-text aria-pressed:border-accent aria-pressed:bg-active aria-pressed:text-fg"
        >
          {option.picture}
        </button>
      ))}
    </div>
  )
}
