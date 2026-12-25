import type { ReactNode } from "react"
import { CircleAlert, CircleCheck, TriangleAlert, X } from "lucide-react"
import { IconButton } from "./Button"
import { strings } from "./strings"

const tones = {
  success: { icon: CircleCheck, color: "text-success" },
  warning: { icon: TriangleAlert, color: "text-warning" },
  error: { icon: CircleAlert, color: "text-danger" },
}

export type Tone = keyof typeof tones

type StatusMessageProps = {
  tone: Tone
  title?: string
  /** One paragraph each. */
  lines?: readonly string[]
  /** Buttons that act on the message. */
  children?: ReactNode
  onDismiss?: () => void
}

/** An outcome or a warning, said where it happened. */
export function StatusMessage({ tone, title, lines = [], children, onDismiss }: StatusMessageProps) {
  const { icon: Icon, color } = tones[tone]
  return (
    <div
      role={tone === "error" ? "alert" : "status"}
      className="flex shrink-0 gap-3 rounded-xl border border-line bg-card px-4 py-2.5"
    >
      <Icon size={16} aria-hidden className={`mt-0.5 shrink-0 ${color}`} />
      <div className="max-h-40 min-w-0 flex-1 overflow-y-auto wrap-anywhere select-text">
        {title && <div className="font-medium">{title}</div>}
        {lines.map((line, index) => (
          <p key={index} className={title ? "text-xs text-fg-secondary" : undefined}>
            {line}
          </p>
        ))}
        {children && <div className="mt-2 flex gap-2">{children}</div>}
      </div>
      {onDismiss && (
        <div className="-my-1 -mr-2">
          <IconButton icon={X} label={strings.dismiss} onClick={onDismiss} />
        </div>
      )}
    </div>
  )
}
