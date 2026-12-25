import type { ButtonHTMLAttributes } from "react"
import { LoaderCircle, type LucideIcon } from "lucide-react"
import { strings } from "./strings"

const FOCUS_RING = "outline-offset-2 focus-visible:outline-2 focus-visible:outline-signature-text"

const looks = {
  primary: "border-transparent bg-signature text-on-signature hover:bg-signature-hover",
  secondary: "border-line bg-control text-fg hover:border-accent hover:bg-control-hover",
  ghost: "border-transparent text-fg-secondary hover:bg-control hover:text-fg",
  danger: "border-transparent bg-danger-fill text-on-danger hover:bg-danger-fill-hover",
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant: keyof typeof looks
  /** Shows a spinner over the label, which keeps its room. */
  isLoading?: boolean
  icon?: LucideIcon
}

export function Button({ variant, isLoading = false, disabled, icon: Icon, children, ...properties }: ButtonProps) {
  return (
    <button
      type="button"
      disabled={disabled || isLoading}
      aria-busy={isLoading}
      className={`relative h-8 shrink-0 rounded-lg border px-3 font-medium ${FOCUS_RING} disabled:pointer-events-none ${isLoading ? "" : "disabled:opacity-50"} ${looks[variant]}`}
      {...properties}
    >
      <span className={`flex items-center justify-center gap-2 ${isLoading ? "invisible" : ""}`}>
        {Icon && <Icon size={16} aria-hidden />}
        {children}
      </span>
      {isLoading && <LoaderCircle size={16} className="absolute inset-0 m-auto motion-safe:animate-spin" />}
    </button>
  )
}

/** An action that isn't built yet: it can be reached, to say so, and does nothing. */
export function UnavailableButton({ icon: Icon, label }: { icon?: LucideIcon; label: string }) {
  return (
    <button
      type="button"
      aria-disabled
      aria-description={strings.notAvailable}
      data-tooltip={strings.notAvailable}
      className={`flex h-8 shrink-0 items-center gap-2 rounded-lg border border-line bg-control px-3 font-medium opacity-50 ${FOCUS_RING}`}
    >
      {Icon && <Icon size={16} aria-hidden />}
      {label}
    </button>
  )
}

type ToggleButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  isOn: boolean
  /** A pill is for a filter. */
  shape?: "box" | "pill"
  icon?: LucideIcon
}

/** An option that is on or off. */
export function ToggleButton({ isOn, shape = "box", icon: Icon, children, ...properties }: ToggleButtonProps) {
  return (
    <button
      type="button"
      aria-pressed={isOn}
      className={`flex shrink-0 items-center gap-2 border border-line px-3 text-fg-secondary ${FOCUS_RING} hover:border-accent hover:text-fg disabled:pointer-events-none disabled:opacity-50 aria-pressed:border-accent aria-pressed:bg-active aria-pressed:text-fg ${shape === "box" ? "h-8 rounded-lg bg-control font-medium" : "h-7 rounded-full"}`}
      {...properties}
    >
      {Icon && <Icon size={16} aria-hidden />}
      {children}
    </button>
  )
}

type IconButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "aria-label"> & { icon: LucideIcon; label: string }

/** A 32 px icon box, named by its tooltip. */
export function IconButton({ icon: Icon, label, ...properties }: IconButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      data-tooltip={label}
      className={`flex size-8 shrink-0 items-center justify-center rounded-lg text-fg-secondary ${FOCUS_RING} hover:bg-control hover:text-fg disabled:pointer-events-none disabled:opacity-30 aria-[current]:bg-active aria-[current]:text-fg`}
      {...properties}
    >
      <Icon size={16} aria-hidden />
    </button>
  )
}
