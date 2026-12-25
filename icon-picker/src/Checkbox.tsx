import type { InputHTMLAttributes } from "react"

type CheckboxProps = InputHTMLAttributes<HTMLInputElement> & {
  /** Some of what it stands for is ticked. */
  isHalfTicked?: boolean
}

export function Checkbox({ isHalfTicked = false, ...properties }: CheckboxProps) {
  return (
    <input
      type="checkbox"
      ref={(input) => {
        if (input) input.indeterminate = isHalfTicked
      }}
      className="size-4 shrink-0 accent-signature-text outline-offset-2 focus-visible:outline-2 focus-visible:outline-signature-text disabled:opacity-50"
      {...properties}
    />
  )
}
