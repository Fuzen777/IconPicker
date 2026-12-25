import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { attachTooltipHost } from "@fuzen/ui/core"
import { App } from "./App"
import "./index.css"

// For the shared title bar's buttons, which carry their tooltip in `data-tooltip`.
attachTooltipHost()

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
