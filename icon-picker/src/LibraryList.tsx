import { Folder, TriangleAlert } from "lucide-react"
import type { LibraryView } from "./bindings/LibraryView"
import { Button } from "./Button"
import { folderName } from "./files"
import { strings } from "./strings"
import { TruncatedText } from "./TruncatedText"

const text = strings.libraries

type LibraryListProps = {
  libraries: readonly LibraryView[]
  /** What the button of each library does. */
  action: string
  /** The action is only for a library that is still there. */
  needsFolder?: boolean
  onAct: (library: string) => void
}

/** The folders rescanned often, each with one button. */
export function LibraryList({ libraries, action, needsFolder = false, onAct }: LibraryListProps) {
  if (libraries.length === 0) return <p className="text-fg-secondary">{text.none}</p>
  return (
    <ul className="rounded-xl border border-line bg-card">
      {libraries.map(({ folder, isThere }) => (
        <li key={folder} className="flex min-h-14 items-center gap-3 border-t border-line px-4 py-2 first:border-t-0">
          <Folder size={16} aria-hidden className="shrink-0 text-fg-secondary" />
          <div className="flex min-w-0 flex-1 flex-col">
            <TruncatedText text={folderName(folder)} className="font-medium" />
            <TruncatedText text={folder} className="text-xs text-fg-secondary" />
            {!isThere && (
              <span className="flex items-center gap-1 text-xs text-warning">
                <TriangleAlert size={12} aria-hidden />
                {text.notFound}
              </span>
            )}
          </div>
          {(isThere || !needsFolder) && (
            <Button variant="secondary" aria-label={text.actionOn(action, folder)} onClick={() => onAct(folder)}>
              {action}
            </Button>
          )}
        </li>
      ))}
    </ul>
  )
}
