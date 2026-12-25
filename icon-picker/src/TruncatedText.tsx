type TruncatedTextProps = {
  text: string
  className?: string
  /** Shown on hover instead of the text, whether or not it is cut short. */
  hint?: string
}

/** One line of text, whose tooltip holds the whole of it once it is cut short. */
export function TruncatedText({ text, className = "", hint }: TruncatedTextProps) {
  return (
    <span
      className={`truncate ${className}`}
      onPointerEnter={({ currentTarget }) => {
        const isCut = currentTarget.scrollWidth > currentTarget.clientWidth
        currentTarget.dataset.tooltip = hint ?? (isCut ? text : "")
      }}
    >
      {text}
    </span>
  )
}
