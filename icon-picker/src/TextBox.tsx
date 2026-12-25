import type { InputHTMLAttributes } from "react"

type TextBoxProps = Omit<InputHTMLAttributes<HTMLInputElement>, "onChange"> & { onChange: (text: string) => void }

export function TextBox({ onChange, className = "", ...properties }: TextBoxProps) {
  return (
    <input
      type="text"
      autoComplete="off"
      spellCheck={false}
      onChange={(event) => onChange(event.target.value)}
      className={`h-8 min-w-0 rounded-lg border border-line bg-control px-3 text-fg outline-none select-text placeholder:text-fg-muted focus:border-accent ${className}`}
      {...properties}
    />
  )
}
