import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { attachTooltipHost } from "@fuzen/ui/core"
import { ToastProvider } from "@fuzen/ui/react"
import { currentFolder, loadDataMoveReport, loadSettings, showWindow } from "./api"
import { App } from "./App"
import { ErrorBoundary, Failure } from "./ErrorBoundary"
import { noteError } from "./errors"
import "./index.css"

/** Windows' key codes, the same wherever the layout puts the letter. */
const F5_KEY = 116
const R_KEY = 82

// An app, not a web page: no browser menu, and no reloading once it is built.
document.addEventListener("contextmenu", (event) => event.preventDefault())
if (import.meta.env.PROD) {
  document.addEventListener("keydown", (event) => {
    if (event.keyCode === F5_KEY || (event.ctrlKey && event.keyCode === R_KEY)) event.preventDefault()
  })
}

// Every `data-tooltip` shows as the app's own tooltip.
attachTooltipHost()

const root = createRoot(document.getElementById("root")!)
try {
  const [settings, folder, dataMove] = await Promise.all([loadSettings(), currentFolder(), loadDataMoveReport()])
  // Before the first drawing, so it never shows in the other theme.
  document.documentElement.dataset.theme = settings.theme
  root.render(
    <StrictMode>
      <ErrorBoundary>
        <ToastProvider bottomOffset={16}>
          <App start={{ settings, folder, dataMove }} />
        </ToastProvider>
      </ErrorBoundary>
    </StrictMode>,
  )
} catch (error) {
  root.render(<Failure message={await noteError(error)} />)
  void showWindow()
}
