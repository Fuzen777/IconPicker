import { Download, FolderOpen, type LucideIcon } from "lucide-react"
import type { FileAction } from "./files"
import { strings } from "./strings"

/** What dropping the dragged files does, over Single's page or, for a folder, the whole window. Never takes the pointer. */
export function FileDragOverlay({ action }: { action: FileAction }) {
  if (action === "useAsIcon") {
    return <DropTarget className="top-12 bg-control-hover" icon={Download} label={strings.files.useAsIcon} />
  }
  if (action === "openFolder") {
    return <DropTarget className="top-0 bg-page/70" icon={FolderOpen} label={strings.files.openFolder} />
  }
  return action === "none" || action === "startIcon" ? null : <Notice text={strings.files[action]} />
}

function DropTarget({ className, icon: Icon, label }: { className: string; icon: LucideIcon; label: string }) {
  return (
    <div
      className={`pointer-events-none absolute inset-0 z-10 flex items-center justify-center border-2 border-accent ${className}`}
    >
      <DropLabel icon={Icon} label={label} />
    </div>
  )
}

function DropLabel({ icon: Icon, label }: { icon: LucideIcon; label: string }) {
  return (
    <div className="flex items-center gap-2 rounded-lg bg-tooltip px-3.5 py-2 font-semibold text-on-tooltip shadow-float">
      <Icon size={16} aria-hidden />
      {label}
    </div>
  )
}

/** Over the part of a page that takes the dragged files. `className` places the label and rounds the ring as the part is. */
export function PartDropTarget({ className, label = strings.files.useAsIcon }: { className: string; label?: string }) {
  return (
    <div
      className={`pointer-events-none absolute inset-0 z-10 flex items-center border-2 border-accent bg-control-hover ${className}`}
    >
      <DropLabel icon={Download} label={label} />
    </div>
  )
}

/** A line at the bottom of the window. */
export function Notice({ text }: { text: string }) {
  return (
    <div role="status" className="pointer-events-none absolute inset-x-0 bottom-6 z-10 flex justify-center px-6">
      <div className="rounded-lg bg-tooltip px-3.5 py-2 text-on-tooltip shadow-float">{text}</div>
    </div>
  )
}
