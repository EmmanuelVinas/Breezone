/** What a light looks like when lit (`light@1`): its colour, or its white. */
export type LightLook = {
  color_temp?: number
  color?: string
  mode?: "white" | "color"
}

/** The color of a white of `kelvin` (approximation of Tanner Helland), for the display only. */
export function kelvinColor(kelvin: number) {
  const k = kelvin / 100
  const clamp = (v: number) => Math.round(Math.min(255, Math.max(0, v)))
  const r = k <= 66 ? 255 : 329.698727446 * Math.pow(k - 60, -0.1332047592)
  const g =
    k <= 66
      ? 99.4708025861 * Math.log(k) - 161.1195681661
      : 288.1221695283 * Math.pow(k - 60, -0.0755148492)
  const b =
    k >= 66
      ? 255
      : k <= 19
        ? 0
        : 138.5177312231 * Math.log(k - 10) - 305.0447927307
  return `rgb(${clamp(r)}, ${clamp(g)}, ${clamp(b)})`
}

/** What a lit light looks like: its color, or its white. */
export function glow(s: LightLook) {
  if (s.mode === "color" && s.color) return s.color
  if (s.color_temp) return kelvinColor(s.color_temp)
  return "#ffd59a"
}
