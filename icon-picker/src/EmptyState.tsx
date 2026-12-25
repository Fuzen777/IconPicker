import type { ReactNode } from "react"
import type { LucideIcon } from "lucide-react"

type EmptyStateProps = {
  icon: LucideIcon
  title: string
  text: string
  /** The title's level, under the headings around it. */
  heading?: "h2" | "h3"
  /** The action that fills it. */
  children?: ReactNode
}

/** Takes the place of a list that has nothing to show. */
export function EmptyState({ icon: Icon, title, text, heading: Heading = "h2", children }: EmptyStateProps) {
  return (
    <div className="mx-auto flex h-full max-w-90 flex-col items-center justify-center gap-2 px-4 text-center">
      <Icon size={32} strokeWidth={1.5} aria-hidden className="text-fg-muted" />
      <Heading className="font-semibold">{title}</Heading>
      <p className="text-fg-secondary">{text}</p>
      {children && <div className="mt-2">{children}</div>}
    </div>
  )
}
