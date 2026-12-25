import { useEffect, useEffectEvent, useId, useState } from "react"
import { inspectPatchableExe } from "./api"
import type { InspectedExe } from "./bindings/InspectedExe"
import type { PatchChoices } from "./bindings/PatchChoices"
import { Button } from "./Button"
import { Checkbox } from "./Checkbox"
import { DialogFrame } from "./Dialog"
import { fileName } from "./files"
import { describeFileSize } from "./fileSize"
import { Select } from "./Select"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"

const text = strings.patchDialog

/** The exe to patch, and whether to keep a full copy of it. */
export type PatchAnswer = { exe: number; keepsFullCopy: boolean }

type PatchExeDialogProps = {
  /** Never without an exe. */
  choices: PatchChoices
  /** Null when it was cancelled. */
  onClose: (answer: PatchAnswer | null) => void
}

/** Asks before an exe's own icon is replaced: which exe, what that breaks, and what to keep of the original. */
export function PatchExeDialog({ choices, onClose }: PatchExeDialogProps) {
  const id = useId()
  const [exe, setExe] = useState(choices.exes[0])
  // With the exe it is about: another one can be chosen before its answer comes.
  const [inspected, setInspected] = useState<{ exe: number; result: InspectedExe } | null>(null)
  const [keepsFullCopy, setKeepsFullCopy] = useState(false)

  const receive = useEffectEvent((exe: number, result: InspectedExe | null) => {
    if (result === null) onClose(null)
    else setInspected({ exe, result })
  })
  useEffect(() => {
    let isShown = true
    void inspectPatchableExe(exe.id).then((result) => isShown && receive(exe.id, result))
    return () => {
      isShown = false
    }
  }, [exe.id])

  const file = fileName(exe.path)
  const result = inspected?.exe === exe.id ? inspected.result : null
  const canPatch = result !== null && result.inspection.hasIcon && !result.inspection.hasAppendedData
  const canKeepCopy = canPatch && !result.isPatched
  return (
    <DialogFrame
      role="dialog"
      title={text.title(file)}
      describedBy={`${id}-intro`}
      onEscape={() => onClose(null)}
      buttons={
        <>
          <Button autoFocus variant="ghost" onClick={() => onClose(null)}>
            {strings.cancel}
          </Button>
          <Button
            variant="primary"
            disabled={!canPatch}
            isLoading={result === null}
            onClick={() => onClose({ exe: exe.id, keepsFullCopy: canKeepCopy && keepsFullCopy })}
          >
            {text.confirm}
          </Button>
        </>
      }
    >
      <div className="-mx-1 flex min-h-0 flex-col gap-3 overflow-y-auto px-1 pb-0.5">
        <p id={`${id}-intro`} className="text-fg-secondary">
          {text.intro}
        </p>
        {choices.exes.length > 1 && (
          <label className="flex flex-col gap-1">
            {text.exe}
            <Select
              options={choices.exes.map(({ id, path }) => ({ value: id, label: path }))}
              value={exe.id}
              onChange={(id) => setExe(choices.exes.find((exe) => exe.id === id)!)}
            />
          </label>
        )}
        {result && <Warnings file={file} result={result} canPatch={canPatch} antiCheat={choices.antiCheat} />}
        {canPatch && result.isPatched && <p className="text-xs text-fg-secondary">{text.alreadyPatched}</p>}
        {canKeepCopy && (
          <label className="grid grid-cols-[auto_1fr] items-center gap-x-2 gap-y-0.5">
            <Checkbox checked={keepsFullCopy} onChange={(event) => setKeepsFullCopy(event.target.checked)} />
            {text.keepFullCopy(describeFileSize(result.inspection.size))}
            <span className="col-start-2 text-xs text-fg-secondary">{text.keepFullCopyHint}</span>
          </label>
        )}
      </div>
    </DialogFrame>
  )
}

type WarningsProps = { file: string; result: InspectedExe; canPatch: boolean; antiCheat: string | null }

function Warnings({ file, result, canPatch, antiCheat }: WarningsProps) {
  const { isRunning, hasIcon, hasAppendedData, isSigned } = result.inspection
  return (
    <>
      {isRunning && <StatusMessage tone="warning" title={text.runningTitle(file)} lines={[text.running]} />}
      {!hasIcon && <StatusMessage tone="error" title={text.noIconTitle} lines={[text.noIcon]} />}
      {hasIcon && hasAppendedData && (
        <StatusMessage tone="error" title={text.appendedDataTitle} lines={[text.appendedData]} />
      )}
      {canPatch && antiCheat !== null && (
        <StatusMessage tone="error" title={text.antiCheatTitle(antiCheat)} lines={[text.antiCheat]} />
      )}
      {canPatch && isSigned && !result.isPatched && (
        <StatusMessage tone="warning" title={text.signedTitle} lines={[text.signed]} />
      )}
    </>
  )
}
