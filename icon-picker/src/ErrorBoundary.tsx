import { Component, type ReactNode } from "react"
import { TitleBar } from "@fuzen/ui/tauri/react"
import { showWindow } from "./api"
import { Button } from "./Button"
import { messageOf, noteError } from "./errors"
import { strings } from "./strings"

/** What shows when the page can't be drawn at all, still with the window's buttons. */
export function Failure({ message }: { message: string }) {
  return (
    <div className="flex h-full flex-col">
      <TitleBar height={48} />
      <div className="flex flex-1 flex-col items-center justify-center gap-4 p-6 text-center">
        <h1 className="text-xl font-semibold">{strings.errorDialog.title}</h1>
        <p className="max-w-xl whitespace-pre-line text-fg-secondary select-text">{message}</p>
        <Button variant="primary" onClick={() => location.reload()}>
          {strings.errorDialog.reload}
        </Button>
      </div>
    </div>
  )
}

export class ErrorBoundary extends Component<{ children: ReactNode }, { message: string | null }> {
  state = { message: null }

  static getDerivedStateFromError(error: unknown) {
    return { message: messageOf(error) }
  }

  componentDidCatch(error: unknown) {
    void noteError(error).then((message) => this.setState({ message }))
    void showWindow()
  }

  render() {
    return this.state.message === null ? this.props.children : <Failure message={this.state.message} />
  }
}
