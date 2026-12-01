import { Activity, Circle, Palette, Wind } from "lucide-react"
import { t } from "@/lib/i18n"

/** What brings the colour of a deck's lights to life. */
export const LIGHT_EFFECTS = [
  { id: "fixed", label: t("Fixe"), Icon: Circle },
  { id: "breathe", label: t("Respiration"), Icon: Wind },
  { id: "cycle", label: t("Nuances"), Icon: Palette },
  { id: "beat", label: t("Au rythme"), Icon: Activity },
] as const

export const LIGHT_SPEEDS = [
  { id: "slow", label: t("Lent") },
  { id: "medium", label: t("Moyen") },
  { id: "fast", label: t("Rapide") },
] as const

/** The colours a deck's lights or a track may take. */
export const LIGHT_COLORS = [
  "#ffb46b",
  "#ff3b3b",
  "#ff8a1f",
  "#ffd21f",
  "#35d96b",
  "#22d3ee",
  "#3b82f6",
  "#a855f7",
  "#ec4899",
]
