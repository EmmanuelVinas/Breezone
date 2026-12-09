import {
  Droplets,
  Fan,
  Heater,
  Lamp,
  Plug,
  Refrigerator,
  Tv,
  WashingMachine,
  type LucideIcon,
  type LucideProps,
} from "lucide-react"
import { createElement } from "react"
import type { DeviceView } from "@/lib/api"
import { t } from "@/lib/i18n"

/** What a plug may feed, as the server knows it (`USAGES`). */
export type PlugUsage =
  | "light"
  | "heater"
  | "fan"
  | "appliance"
  | "media"
  | "pump"
  | "fridge"
  | "other"

export const USAGES: { id: PlugUsage; label: string; icon: LucideIcon }[] = [
  { id: "light", label: t("Lampe"), icon: Lamp },
  { id: "heater", label: t("Chauffage"), icon: Heater },
  { id: "fan", label: t("Ventilateur"), icon: Fan },
  { id: "appliance", label: t("Électroménager"), icon: WashingMachine },
  { id: "media", label: t("Box, TV"), icon: Tv },
  { id: "pump", label: t("Pompe"), icon: Droplets },
  { id: "fridge", label: t("Froid"), icon: Refrigerator },
  { id: "other", label: t("Autre"), icon: Plug },
]

/** The icon of what a plug feeds (a plug when nothing is said). */
export function usageIcon(d: Pick<DeviceView, "usage">): LucideIcon {
  return USAGES.find((u) => u.id === d.usage)?.icon ?? Plug
}

/** A plug said to feed a lamp: shown with the lights too. */
export const isLampPlug = (d: DeviceView) =>
  d.usage === "light" && d.traits.includes("switch.relay@1")

/** The safety stops offered (minutes). */
export const AUTO_OFF_CHOICES = [30, 60, 120, 240, 480, 720]

/** "2 h", "30 min". */
export function minutesText(m: number) {
  if (m < 60) return t("{n} min", { n: m })
  const h = Math.floor(m / 60)
  const rest = m % 60
  return rest
    ? t("{h} h {m}", { h, m: String(rest).padStart(2, "0") })
    : t("{h} h", { h })
}

/** The icon of what a plug feeds, as a component declared once. */
export function UsageIcon({
  of,
  ...props
}: { of: Pick<DeviceView, "usage"> } & LucideProps) {
  return createElement(usageIcon(of), props)
}
