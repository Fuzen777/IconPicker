type SegmentedControlProps<Value extends string> = {
  label: string
  /** Null while nothing is chosen. */
  value: Value | null
  options: readonly { value: Value; label: string; isDisabled?: boolean }[]
  onChange: (value: Value) => void
  "aria-describedby"?: string
}

/** A few options side by side, one of them chosen. */
export function SegmentedControl<Value extends string>(props: SegmentedControlProps<Value>) {
  const { label, value, options, onChange } = props
  return (
    <div
      role="group"
      aria-label={label}
      aria-describedby={props["aria-describedby"]}
      className="flex h-8 w-fit shrink-0 gap-0.5 rounded-lg border border-line bg-control p-0.5"
    >
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          aria-pressed={option.value === value}
          disabled={option.isDisabled}
          onClick={() => option.value !== value && onChange(option.value)}
          className="min-w-20 rounded-md border border-transparent px-3 text-fg-secondary outline-offset-1 hover:text-fg focus-visible:outline-2 focus-visible:outline-signature-text disabled:pointer-events-none disabled:opacity-50 aria-pressed:border-accent aria-pressed:bg-active aria-pressed:font-medium aria-pressed:text-fg"
        >
          {option.label}
        </button>
      ))}
    </div>
  )
}
