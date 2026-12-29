import { useRef, useState, type ReactNode } from "react"
import { ArrowLeft, FolderSearch, Palette } from "lucide-react"
import type { BuilderProblem } from "./bindings/BuilderProblem"
import type { BuilderView } from "./bindings/BuilderView"
import { BuilderDefaults } from "./BuilderDefaults"
import { BuilderPreview } from "./BuilderPreview"
import { Button } from "./Button"
import { Checkbox } from "./Checkbox"
import { ColorButton } from "./ColorButton"
import { IconGrid } from "./IconGrid"
import { IconList } from "./IconList"
import { BackgroundSettings, SizeSlider } from "./LookSettings"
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
          ) : builder.isDefaultLookOpen ? (
            <Pane title={text.defaultLook} onBack={() => void builder.closeDefaultLook()}>
              <div className="-m-1 min-h-0 flex-1 overflow-y-auto p-1 pr-3">
                <p className="mb-3 text-fg-secondary">{text.defaultLookDescription}</p>
                <BuilderDefaults />
              </div>
            </Pane>
          ) : (
            <BuilderSettings builder={builder} view={view} />
          )}
        </>
      )}
    </div>
  )
}

/** Something else in place of the settings: icons to pick from, or the default look. */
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

      <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
        <h2 className="font-semibold">{text.background}</h2>
        <div className="flex flex-wrap gap-2">
          <div className="flex" data-tooltip={text.setAsDefaultHint}>
            <Button variant="secondary" disabled={view.isDefaultStyle} onClick={() => void builder.setAsDefault()}>
              {text.setAsDefault}
            </Button>
          </div>
          <Button variant="secondary" onClick={builder.openDefaultLook}>
            {text.editDefaultLook}
          </Button>
        </div>
      </div>
      {view.hardlyShows && (
        <StatusMessage tone="warning" lines={[text.hardlyShows]}>
          {view.canFixIcon && (
            <Button variant="secondary" onClick={() => change({ type: "fixIcon" })}>
              {text.fixIcon}
            </Button>
          )}
          <Button variant="secondary" onClick={() => change({ type: "fixBackground" })}>
            {text.fixBackground}
          </Button>
        </StatusMessage>
      )}
      <BackgroundSettings view={view} change={change} />
      <div className="mt-2 flex">
        <SizeSlider view={view} change={change} />
      </div>

      <label className="flex flex-col gap-1">
        {text.name}
        <TextBox value={view.name} onChange={(name) => change({ type: "name", name })} />
      </label>
    </div>
  )
}
