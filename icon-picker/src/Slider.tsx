import { useId, useRef } from "react"
import { strings } from "./strings"
import { useWheel } from "./wheel"

type SliderProps = {
  label: string
  /** In percent, as the range. */
  value: number
  minimum: number
  maximum: number
  step: number
  onChange: (value: number) => void
  /** The wheel turned over it, by whole notches. */
  onNudge: (steps: number) => void
  /** A right-click puts it back. */
  onReset: () => void
}

export function Slider({ label, value, minimum, maximum, step, onChange, onNudge, onReset }: SliderProps) {
  const id = useId()
  const element = useRef<HTMLDivElement>(null)
  useWheel(element, onNudge)
  return (
    <div
      ref={element}
      className="flex min-w-0 flex-1 flex-col"
      data-tooltip={strings.builder.sliderHint}
      onContextMenu={(event) => {
        event.preventDefault()
        onReset()
      }}
    >
      <div className="flex justify-between gap-2">
        <label htmlFor={id}>{label}</label>
        <output htmlFor={id} className="text-fg-secondary tabular-nums">
          {strings.builder.percent(value)}
        </output>
      </div>
      <input
        id={id}
        type="range"
        min={minimum}
        max={maximum}
        step={step}
        value={value}
        onChange={(event) => onChange(event.target.valueAsNumber)}
        className="h-6 w-full accent-signature-text outline-offset-2 focus-visible:outline-2 focus-visible:outline-signature-text"
      />
    </div>
  )
}
