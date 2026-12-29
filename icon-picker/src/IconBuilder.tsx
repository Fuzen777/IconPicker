import { useRef, useState, type ReactNode } from "react"
import { ArrowLeft, FolderSearch, Palette } from "lucide-react"
import type { BuilderProblem } from "./bindings/BuilderProblem"
import type { BuilderView } from "./bindings/BuilderView"
import type { IconShape } from "./bindings/IconShape"
import { BuilderPreview } from "./BuilderPreview"
import { Button } from "./Button"
import { Checkbox } from "./Checkbox"
import { ColorButton } from "./ColorButton"
import { IconGrid } from "./IconGrid"
import { IconList } from "./IconList"
import { Slider } from "./Slider"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"
import { TextBox } from "./TextBox"
import { TruncatedText } from "./TruncatedText"
import type { Builder } from "./useBuilder"
import { useElementSize } from "./useElementSize"

const text = strings.builder

/** The preview's 208 px, the gap, and the room the settings need beside it. */
const SIDE_BY_SIDE_WIDTH = 532
/** The preview at its full size, with the small ones under it. */
const FULL_PREVIEW_HEIGHT = 380

/** Builds an icon: a glyph, its color, the shape behind it and its size, with the result beside them. */
export function IconBuilder({ builder }: { builder: Builder }) {
  const root = useRef<HTMLDivElement>(null)
  const { width, height } = useElementSize(root)
  const { view } = builder
  const isStacked = width < SIDE_BY_SIDE_WIDTH
  return (
    <div ref={root} className={`flex min-h-0 min-w-0 flex-1 ${isStacked ? "flex-col gap-4" : "gap-6"}`}>
      {view && width > 0 && (
        <>
          <BuilderPreview
            builder={builder}
            view={view}
            isSmall={isStacked || height < FULL_PREVIEW_HEIGHT}
            isWide={isStacked}
          />
          {view.module ? (
            <Pane title={view.module.name} onBack={() => void builder.leaveModule()}>
              <div className="-mx-1 min-h-0 flex-1">
                <IconGrid
                  label={view.module.name}
                  icons={view.module.icons}
                  choice={null}
                  onPick={(icon) => void builder.pickModuleIcon(icon)}
                />
              </div>
            </Pane>
          ) : builder.isListOpen ? (
            <Pane title={text.builtInIcons} onBack={builder.closeList}>
              <IconList onPickBuiltIn={(id, style) => void builder.pickBuiltIn(id, style)} />
            </Pane>
          ) : (
            <BuilderSettings builder={builder} view={view} />
          )}
        </>
      )}
    </div>
  )
}

/** Icons to pick from, in place of the settings. */
function Pane({ title, onBack, children }: { title: string; onBack: () => void; children: ReactNode }) {
  return (
    <section aria-label={title} className="flex min-h-0 min-w-0 flex-1 flex-col gap-3">
      <div className="flex items-center gap-2">
        <Button variant="ghost" icon={ArrowLeft} onClick={onBack}>
          {text.back}
        </Button>
        <h2 className="flex min-w-0 font-semibold">
          <TruncatedText text={title} />
        </h2>
      </div>
      {children}
    </section>
  )
}

function describeProblem(problem: BuilderProblem): string {
  if (problem.type === "noIcon") return strings.picker.noIcon(problem.file)
  if (problem.type === "unreadableFile") return text.unreadableFile(problem.file)
  return problem.type === "nothingToDraw" ? text.nothingToDraw : text.unreadableSource
}

function BuilderSettings({ builder, view }: { builder: Builder; view: BuilderView }) {
  const [isBrowsing, setIsBrowsing] = useState(false)
  const { change } = builder
  const { recentColors } = view

  const browse = async () => {
    setIsBrowsing(true)
    try {
      await builder.browse(strings.picker.fileKind)
    } finally {
      setIsBrowsing(false)
    }
  }

  return (
    <div className="-m-1 flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-1 pr-3">
      {view.problem && <StatusMessage tone="warning" lines={[describeProblem(view.problem)]} />}

      <h2 className="font-semibold">{text.icon}</h2>
      <p className="flex text-fg-secondary">
        <TruncatedText text={view.source === null ? text.noSource : text.from(view.source)} />
      </p>
      <div className="flex flex-wrap gap-2">
        <Button variant="secondary" icon={Palette} onClick={builder.openList}>
          {text.builtInIcons}
        </Button>
        <Button variant="secondary" icon={FolderSearch} isLoading={isBrowsing} onClick={() => void browse()}>
          {strings.picker.browse}
        </Button>
      </div>
      {view.hasSeveralColors && <p className="text-xs text-fg-secondary">{text.severalColors}</p>}
      {view.canRecolor && (
        <div className="flex min-h-8 flex-wrap items-center gap-x-4 gap-y-2">
          <label className="flex items-center gap-2">
            <Checkbox
              checked={view.isRecolored}
              onChange={(event) => change({ type: "recolor", isOn: event.target.checked })}
            />
            {text.recolor}
          </label>
          {view.isRecolored && (
            <ColorButton
              label={text.iconColor}
              color={view.iconColor}
              recentColors={recentColors}
              onChange={(color) => change({ type: "iconColor", color })}
            />
          )}
        </div>
      )}

      <h2 className="mt-2 font-semibold">{text.background}</h2>
      <BackgroundSettings view={view} change={change} />
      <div className="mt-2 flex">
        <SizeSlider view={view} change={change} />
      </div>
      <div className="flex" data-tooltip={text.setAsDefaultHint}>
        <Button variant="secondary" disabled={view.isDefaultStyle} onClick={() => void builder.setAsDefault()}>
          {text.setAsDefault}
        </Button>
      </div>

      <label className="flex flex-col gap-1">
        {text.name}
        <TextBox value={view.name} onChange={(name) => change({ type: "name", name })} />
      </label>
    </div>
  )
}

type StyleSettingsProps = { view: BuilderView; change: Builder["change"] }

/** The shape behind the glyph, with its color, its outline and whether the glyph covers it. */
export function BackgroundSettings({ view, change }: StyleSettingsProps) {
  const { recentColors } = view
  return (
    <>
      <ShapeChoice shape={view.shape} onChange={(shape) => change({ type: "shape", shape })} />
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
      minimum={view.isFilled ? 100 : 40}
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
        <path d="M0 2C0 .9.9 0 2 0h7l3 3h12c1.1 0 2 .9 2 2v15c0 1.1-.9 2-2 2H2c-1.1 0-2-.9-2-2Z" />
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
