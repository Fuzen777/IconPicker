import type { ButtonHTMLAttributes } from "react"

const looks = {
  primary: "border-transparent bg-signature text-on-signature hover:bg-signature-hover",
  secondary: "border-line bg-control text-fg-secondary hover:border-accent hover:text-fg",
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant: keyof typeof looks }

export function Button({ variant, ...properties }: ButtonProps) {
  return (
    <button
      type="button"
      className={`h-7 shrink-0 rounded border px-3 text-xs font-medium outline-offset-2 focus-visible:outline-2 focus-visible:outline-signature-text disabled:pointer-events-none disabled:opacity-50 ${looks[variant]}`}
      {...properties}
    />
  )
}
