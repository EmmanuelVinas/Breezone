import type { DeviceView } from "@/lib/api"

type Settings = {
  on?: boolean
  brightness?: number
  color_temp?: number
  color?: unknown
}

const settingsOf = (d: DeviceView) => (d.state ?? {}) as Settings

/** Whether a light has more to set than on and off (its intensity, its white, its colours). */
export function hasSettings(d: DeviceView): boolean {
  const s = settingsOf(d)
  return (
    typeof s.brightness === "number" ||
    typeof s.color_temp === "number" ||
    s.color !== undefined
  )
}

/**
 * The light the panel beside the page details: the one chosen if it has settings, else the first
 * lit one that has some, else the first that has some; none when every light only turns on and off
 * (its card says it all).
 */
export function panelLight(
  lights: DeviceView[],
  selected: number | null
): DeviceView | null {
  const adjustable = lights.filter(hasSettings)
  return (
    adjustable.find((d) => d.id === selected) ??
    adjustable.find((d) => d.available && settingsOf(d).on) ??
    adjustable[0] ??
    null
  )
}
