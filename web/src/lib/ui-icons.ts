import type { LucideIcon } from "lucide-react"
import {
  AppWindow,
  BatteryMedium,
  Blinds,
  Box,
  Cctv,
  DoorOpen,
  Fan,
  Gamepad2,
  Gauge,
  Lightbulb,
  PlugZap,
  Power,
  SolarPanel,
  Speaker,
  Thermometer,
  Tv,
  Wind,
  Zap,
} from "lucide-react"

/** The icons a kind or a module's page may name (`icons` of `GET /api/ui`). */
const ICONS: Record<string, LucideIcon> = {
  thermometer: Thermometer,
  "plug-zap": PlugZap,
  lightbulb: Lightbulb,
  blinds: Blinds,
  "app-window": AppWindow,
  "door-open": DoorOpen,
  fan: Fan,
  wind: Wind,
  power: Power,
  "solar-panel": SolarPanel,
  battery: BatteryMedium,
  zap: Zap,
  gauge: Gauge,
  cctv: Cctv,
  speaker: Speaker,
  tv: Tv,
  gamepad: Gamepad2,
  box: Box,
}

/** The icon of a name, or a box for one this version does not know. */
export const uiIcon = (name: string): LucideIcon => ICONS[name] ?? Box
