import type { SelectHTMLAttributes } from "react"
import { ChevronDown } from "lucide-react"

type SelectProps<Value extends string | number> = Omit<SelectHTMLAttributes<HTMLSelectElement>, "value" | "onChange"> & {
  options: readonly { value: Value; label: string }[]
  value: Value
  onChange: (value: Value) => void
}

/** A list that opens to pick one option. `className` sets its width. */
export function Select<Value extends string | number>(props: SelectProps<Value>) {
  const { options, value, onChange, className = "", ...properties } = props
  return (
    <div className={`relative ${className}`}>
      <select
        value={value}
        onChange={(event) => onChange(options[event.target.selectedIndex].value)}
        className="h-8 w-full appearance-none truncate rounded-lg border border-line bg-control pr-8 pl-2.5 outline-none hover:bg-control-hover focus:border-accent"
        {...properties}
      >
        {options.map(({ value, label }) => (
          <option key={value} value={value}>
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
