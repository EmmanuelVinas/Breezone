/** Themes of the web UI (palettes.css): chosen in the profile, kept here to show it at once on the next visit. */
export const PALETTES = [
  "original",
  "classic",
  "breezone",
  "aurora",
  "graphite",
] as const
export type Palette = (typeof PALETTES)[number]

const STORAGE_KEY = "palette"

function isPalette(value: string | null | undefined): value is Palette {
  return PALETTES.includes(value as Palette)
}

/** The theme shown on the last visit, before the profile answers. */
export function storedPalette(): Palette {
  const stored = localStorage.getItem(STORAGE_KEY)
  return isPalette(stored) ? stored : "original"
}

/** Shows a theme and remembers it on this browser; null or unknown is the original theme. */
export function applyPalette(value: string | null | undefined) {
  const palette = isPalette(value) ? value : "original"
  const root = document.documentElement
  if (palette === "original") delete root.dataset.palette
  else root.dataset.palette = palette
  localStorage.setItem(STORAGE_KEY, palette)
}
