import { useEffect, useRef } from "react"
import { useQuery } from "@tanstack/react-query"
import { mediaProfile, type DeviceView } from "@/lib/api"

/**
 * What a lamp of a real-time area shows at each moment, worked out in the browser as the module of
 * the area works out its frames (the Hue module, `stream.rs`: keep them alike): the deck's colour and
 * brightness, brought to life by its effect; « with the music », how loud the song is where it
 * plays, from its profile.
 */

type State = Record<string, unknown>

function periodMs(speed: string) {
  return speed === "slow" ? 12_000 : speed === "fast" ? 3_000 : 6_000
}

/** « With the music »: the lowest brightness, and the time to fall back after a loud moment. */
function beatShape(speed: string): [number, number] {
  return speed === "slow"
    ? [0.3, 700]
    : speed === "fast"
      ? [0.03, 160]
      : [0.12, 350]
}

/** How loud the song is at `ms`, 0 to 1, against the two seconds around it. */
export function loudnessAt(profile: Uint8Array, ms: number): number | null {
  if (ms < 0 || !profile.length) return null
  const at = ms / 100
  const i = Math.floor(at)
  if (i >= profile.length) return null
  const a = profile[i]
  const b = i + 1 < profile.length ? profile[i + 1] : a
  const v = a + (b - a) * (at - i)
  const around = profile.subarray(
    Math.max(0, i - 20),
    Math.min(profile.length, i + 21)
  )
  let lo = 255
  let hi = 0
  for (const x of around) {
    lo = Math.min(lo, x)
    hi = Math.max(hi, x)
  }
  return hi - lo < 12 ? v / 255 : Math.min(1, Math.max(0, (v - lo) / (hi - lo)))
}

const num = (v: unknown) => (typeof v === "number" ? v : undefined)
const text = (v: unknown) => (typeof v === "string" && v ? v : undefined)

/** The colour a deck's lights take now: the track playing's, else the deck's. */
export function deckLook(deck: DeviceView | undefined): string {
  const s = (deck?.state ?? {}) as State
  const track = num(s.track)
  const colors = Array.isArray(s.track_colors) ? s.track_colors : []
  const ofTrack = track ? text(colors[track - 1]) : undefined
  return ofTrack ?? text(s.light_color) ?? "#ffb46b"
}

/**
 * Drives an element (the glow of a spot) as the lamps of the deck's real-time area: its opacity
 * follows the brightness of each frame, its hue sways with « shades ». Returns the ref to attach.
 */
export function useLiveLight<T extends HTMLElement>(
  deck: DeviceView | undefined,
  on: boolean
) {
  const el = useRef<T | null>(null)
  const s = (deck?.state ?? {}) as State
  const effect = text(s.light_effect) ?? "fixed"
  const url = text(s.track_url)
  const profile = useQuery({
    queryKey: ["media-profile", url],
    queryFn: () => mediaProfile(url!),
    enabled: on && effect === "beat" && !!url,
    staleTime: Infinity,
    refetchInterval: (q) => (q.state.data === null ? 2_000 : false),
    retry: false,
  }).data
  // What the frames read, kept fresh without starting the loop again.
  const now = useRef({ s, profile })
  useEffect(() => {
    now.current = { s, profile }
  })
  // Where the song is: the position last told, and when it was first heard (the browser's clock).
  const heard = useRef<{ position: number; at: number } | null>(null)
  const position = num(s.track_position)
  useEffect(() => {
    if (position !== undefined)
      heard.current = { position, at: performance.now() }
  }, [position])

  useEffect(() => {
    if (!on) return
    let level = 0
    let last = 0
    let frame = 0
    const draw = () => {
      frame = requestAnimationFrame(draw)
      const node = el.current
      if (!node) return
      const { s, profile } = now.current
      const speed = text(s.light_speed) ?? "medium"
      const effect = text(s.light_effect) ?? "fixed"
      const brightness = (num(s.light_brightness) ?? 70) / 100
      const offset = num(s.light_offset) ?? 0
      const t = performance.now()
      const phase = (Date.now() / periodMs(speed)) * Math.PI * 2
      const breathe = 0.25 + 0.75 * (0.5 + 0.5 * Math.cos(phase))
      let factor = 1
      let hue = 0
      if (effect === "breathe") factor = breathe
      else if (effect === "cycle") hue = 25 * Math.sin(phase)
      else if (effect === "beat") {
        const h = heard.current
        const loud =
          profile && h
            ? loudnessAt(profile, h.position * 1000 + 500 + (t - h.at) - offset)
            : null
        if (loud === null) factor = breathe
        else {
          const [floor, fall] = beatShape(speed)
          const dt = last ? Math.min(500, t - last) : 0
          const target = Math.pow(loud, 1.4)
          level = target >= level ? target : Math.max(target, level - dt / fall)
          factor = floor + (1 - floor) * level
        }
      }
      last = t
      node.style.opacity = String(0.62 * factor * brightness)
      node.style.filter = hue ? `hue-rotate(${hue.toFixed(1)}deg)` : ""
    }
    frame = requestAnimationFrame(draw)
    return () => cancelAnimationFrame(frame)
  }, [on])
  return el
}
