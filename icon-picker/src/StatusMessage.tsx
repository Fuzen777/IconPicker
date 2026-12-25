import type { ReactNode } from "react"
import { CircleAlert, CircleCheck, TriangleAlert } from "lucide-react"

const tones = {
  success: { icon: CircleCheck, color: "text-success" },
  warning: { icon: TriangleAlert, color: "text-warning" },
  error: { icon: CircleAlert, color: "text-danger" },
}

type StatusMessageProps = {
  tone: keyof typeof tones
  text: string
  /** The technical cause, under the message. */
  detail?: string
  /** Buttons that act on the message. */
  children?: ReactNode
}

/** An outcome, said where it happened. */
export function StatusMessage({ tone, text, detail, children }: StatusMessageProps) {
  const { icon: Icon, color } = tones[tone]
  return (
    <div
      role={tone === "error" ? "alert" : "status"}
      className="flex items-center gap-3 rounded-xl border border-line bg-card px-4 py-2.5"
    >
      <Icon size={16} aria-hidden className={`shrink-0 ${color}`} />
      <div className="min-w-0 flex-1 select-text">
        {text}
        {detail && <div className="text-xs wrap-anywhere text-fg-muted">{detail}</div>}
      </div>
      {children}
    </div>
  )
}
