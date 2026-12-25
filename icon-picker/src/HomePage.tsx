import { useState } from "react"
import { FolderOpen } from "lucide-react"
import { Button } from "./Button"
import { strings } from "./strings"

export function HomePage({ onChooseFolder }: { onChooseFolder: () => Promise<void> }) {
  const [isChoosing, setIsChoosing] = useState(false)

  const choose = async () => {
    setIsChoosing(true)
    try {
      await onChooseFolder()
    } finally {
      setIsChoosing(false)
    }
  }

  return (
    <div className="h-full overflow-y-auto px-6 py-7">
      <div className="mx-auto flex max-w-[760px] flex-col gap-5">
        <header className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold">{strings.home.title}</h1>
          <p className="text-fg-secondary">{strings.home.description}</p>
        </header>
        <div className="flex h-[200px] flex-col items-center justify-center gap-3 rounded-xl border-[1.5px] border-dashed border-line-strong">
          <FolderOpen size={40} strokeWidth={1.5} aria-hidden className="text-signature-text" />
          <div className="font-semibold">{strings.home.dropHere}</div>
          <Button variant="primary" isLoading={isChoosing} onClick={() => void choose()}>
            {strings.home.chooseFolder}
          </Button>
        </div>
        <section className="flex flex-col gap-1">
          <h2 className="font-semibold">{strings.home.libraries}</h2>
          <p className="text-fg-muted">{strings.home.librariesNotBuilt}</p>
        </section>
      </div>
    </div>
  )
}
