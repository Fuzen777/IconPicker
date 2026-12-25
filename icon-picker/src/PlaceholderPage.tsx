import type { LucideIcon } from "lucide-react"

/** A page that isn't built yet. */
export function PlaceholderPage({ icon: Icon, title, text }: { icon: LucideIcon; title: string; text: string }) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-2 p-6 text-center">
      <Icon size={32} strokeWidth={1.5} aria-hidden className="text-fg-muted" />
      <h1 className="font-semibold">{title}</h1>
      <p className="text-fg-secondary">{text}</p>
    </div>
  )
}
