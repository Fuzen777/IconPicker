import { CircleAlert, CircleCheck, TriangleAlert } from "lucide-react"

/** How an outcome or a warning looks, in a message and on a row. */
export const toneLooks = {
  success: { icon: CircleCheck, color: "text-success" },
  warning: { icon: TriangleAlert, color: "text-warning" },
  error: { icon: CircleAlert, color: "text-danger" },
}

export type Tone = keyof typeof toneLooks
