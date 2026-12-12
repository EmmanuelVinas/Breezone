import { useEffect, useRef } from "react"
import { useQuery } from "@tanstack/react-query"
import { mediaKicks, mediaProfile, type DeviceView } from "@/lib/api"

/**
 * What a lamp of a real-time area shows at each moment, worked out in the browser as the module of
 * the area works out its frames (the Hue module, `stream.rs`: keep them alike): the deck's colour and
 * brightness, brought to life by its effect; « with the music », how loud the song is where it
 * plays, from its profile, and its kicks.
 */

type State = Record<string, unknown>

function periodMs(speed: string) {
  return speed === "slow" ? 12_000 : speed === "fast" ? 3_000 : 6_000
}

/** « With the music », by speed: the light of the room it never goes below (a share of the full
 * brightness, more as the song gets louder), and how fast a hit falls back (ms to fall all the way). */
function beatShape(speed: string): [number, number] {
  return speed === "slow"
    ? [0.45, 700]
    : speed === "fast"
      ? [0.12, 300]
      : [0.32, 380]
}

/** A hit: the song gets that much louder within `HIT_WINDOW_MS`, loud enough, at most every
 * `HIT_GAP_MS`; that much more, it flashes white (fast). */
const HIT_RISE = 0.25
const FLASH_RISE = 0.55
const HIT_WINDOW_MS = 150
const HIT_GAP_MS = 250
const FLASH_MS = 80
/** The song jumped: the kicks passed are not hits. */
const JUMP_MS = 500
/** The drop: a hit where the song, loud (of its loudest), bursts out of a quieter part. */
const DROP_LOUD = 0.7
const DROP_RISE = 0.25
const DROP_BEFORE_MS: [number, number] = [4000, 500]
const DROP_AFTER_MS = 500
/** A strobe: flashes this often (one frame on, two off), so many, and not again before that long. */
const STROBE_PERIOD_MS = 120
const STROBE_FLASHES = 8
const STROBE_REST_MS = 8000
/** Fast, the lamp of the chase turns that much to white with the hit. */
const CHASE_WHITE = 0.6
/** Slow, each lamp follows the song that much later than the one before (a wave); medium, a hit
 * reaches each lamp that much later (a cascade). */
const WAVE_MS = 150
const CASCADE_MS = 70
const HITS_KEPT = 6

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

type Rgb = [number, number, number]

function rgbOf(hex: string): Rgb | null {
  const m = /^#([0-9a-f]{6})$/i.exec(hex.trim())
  if (!m) return null
  const n = parseInt(m[1], 16)
  return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]
}

/** A colour with its hue turned by `degrees` (saturation and value kept). */
function turn([r, g, b]: Rgb, degrees: number): Rgb {
  const max = Math.max(r, g, b)
  const d = max - Math.min(r, g, b)
  if (d <= 0) return [r, g, b]
  let h =
    max === r
      ? 60 * ((((g - b) / d) % 6) + 6)
      : max === g
        ? 60 * ((b - r) / d + 2)
        : 60 * ((r - g) / d + 4)
  h = (((h + degrees) % 360) + 360) % 360
  const c = max
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1))
  const m = max - c
  const k = Math.floor(h / 60)
  const [rr, gg, bb] =
    k === 0
      ? [c, x, 0]
      : k === 1
        ? [x, c, 0]
        : k === 2
          ? [0, c, x]
          : k === 3
            ? [0, x, c]
            : k === 4
              ? [x, 0, c]
              : [c, 0, x]
  return [rr + m, gg + m, bb + m]
}

/** A colour at its most vivid: its hue, fully saturated, at full value (a white stays white). */
function vivid([r, g, b]: Rgb): Rgb {
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  if (max <= 0 || (max - min) / max < 0.15) return [r, g, b]
  return [
    (r - min) / (max - min),
    (g - min) / (max - min),
    (b - min) / (max - min),
  ]
}

/** A colour turned that much (0 to 1) to white. */
const whiter = (rgb: Rgb, by: number): Rgb =>
  rgb.map((c) => c + (1 - c) * Math.min(1, Math.max(0, by))) as Rgb

/** The mean of a profile between two moments of the song (ms), 0 to 1. */
function meanOf(profile: Uint8Array, from: number, to: number): number | null {
  const a = Math.floor(Math.max(0, from) / 100)
  const b = Math.min(profile.length, Math.floor(Math.max(0, to) / 100))
  if (b <= a) return null
  let sum = 0
  for (let i = a; i < b; i++) sum += profile[i]
  return sum / (b - a) / 255
}

const css = ([r, g, b]: Rgb) =>
  `rgb(${Math.round(r * 255)} ${Math.round(g * 255)} ${Math.round(b * 255)})`

/** The colour a deck's lights take now: the track playing's, else the deck's. */
export function deckLook(deck: DeviceView | undefined): string {
  const s = (deck?.state ?? {}) as State
  const track = num(s.track)
  const colors = Array.isArray(s.track_colors) ? s.track_colors : []
  const ofTrack = track ? text(colors[track - 1]) : undefined
  return ofTrack ?? text(s.light_color) ?? "#ffb46b"
}

/** The colours the lamps take: the deck's and the others asked, else, with the music, the colour,
 * its opposite and the two between. */
function palette(s: State, base: Rgb): Rgb[] {
  const others = (Array.isArray(s.light_colors) ? s.light_colors : [])
    .map((c) => (typeof c === "string" ? rgbOf(c) : null))
    .filter((c): c is Rgb => c !== null)
    .slice(0, 7)
  return others.length
    ? [base, ...others]
    : [base, turn(base, 180), turn(base, 90), turn(base, -90)]
}

/** « With the music », for one deck: how loud the song is of late, the hits heard (each moves the
 * colours on) and the last ones (when, how hard), where the song was at the last frame, and the
 * last strobe, shared by all the spots of its area (worked out once a frame). */
type Beat = {
  at: number
  url: string | undefined
  energy: number
  hits: number
  recent: [number, number][]
  flashUntil: number
  lastHit: number
  lastSong: number | null
  strobeFrom: number | null
}
const beats = new Map<number, Beat>()

function listen(
  id: number,
  url: string | undefined,
  profile: Uint8Array,
  kicks: number[] | null | undefined,
  song: number,
  t: number
): Beat {
  let b = beats.get(id)
  if (!b || b.url !== url) {
    b = {
      at: 0,
      url,
      energy: 0,
      hits: 0,
      recent: [],
      flashUntil: 0,
      lastHit: -1e9,
      lastSong: null,
      strobeFrom: null,
    }
    beats.set(id, b)
  }
  if (b.at === t) return b
  const loud = loudnessAt(profile, song) ?? 0
  const rise = loud - (loudnessAt(profile, song - HIT_WINDOW_MS) ?? loud)
  const before = b.lastSong
  b.lastSong = song
  // A kick between the last frame and this one (the song went on, not jumped); without the kicks
  // (yet), a sudden rise.
  const hit = kicks?.length
    ? before !== null &&
      song - before >= 0 &&
      song - before < JUMP_MS &&
      kicks.some((k) => k > before && k <= song)
    : rise >= HIT_RISE && loud >= 0.5
  if (hit && t - b.lastHit >= HIT_GAP_MS) {
    // As loud as the song gets with it, of its loudest: a kick of a quiet part hits less.
    const i = Math.max(0, Math.floor(song / 100))
    const near = profile.subarray(i, Math.min(profile.length, i + 3))
    const level = near.length ? Math.max(...near) / 255 : 1
    b.hits += 1
    b.lastHit = t
    b.recent.push([t, Math.min(1, 0.35 + 0.65 * Math.min(1, level * 1.25))])
    if (b.recent.length > HITS_KEPT) b.recent.shift()
    if (rise >= FLASH_RISE) b.flashUntil = t + FLASH_MS
    const after = meanOf(profile, song, song + DROP_AFTER_MS)
    const earlier = meanOf(
      profile,
      song - DROP_BEFORE_MS[0],
      song - DROP_BEFORE_MS[1]
    )
    const rested =
      b.strobeFrom === null ||
      t - b.strobeFrom >= STROBE_PERIOD_MS * STROBE_FLASHES + STROBE_REST_MS
    if (
      rested &&
      after !== null &&
      earlier !== null &&
      after >= DROP_LOUD &&
      after - earlier >= DROP_RISE
    )
      b.strobeFrom = t
  }
  const dt = b.at ? Math.min(500, Math.max(0, t - b.at)) : 0
  b.energy += (loud - b.energy) * Math.min(1, dt / 1500)
  b.at = t
  return b
}

/** Where a lamp sits in its area: its place, and how many lamps the area has. */
export type Lamp = { index: number; count: number }

/** What a lamp shows at `t`: its brightness factor and colour, as the Hue module works it out
 * (`stream.rs`, `Live::lamps`). */
export function lampAt(
  deck: DeviceView,
  s: State,
  lamp: Lamp,
  profile: Uint8Array | null | undefined,
  kicks: number[] | null | undefined,
  song: number | null,
  t: number
): [number, Rgb] {
  const base = rgbOf(deckLook(deck)) ?? [1, 0.7, 0.42]
  const speed = text(s.light_speed) ?? "medium"
  const effect = text(s.light_effect) ?? "fixed"
  const hasOthers = Array.isArray(s.light_colors) && s.light_colors.length > 0
  const { index: i, count: n } = lamp
  const phase = (Date.now() / periodMs(speed)) * Math.PI * 2
  const breathe = 0.25 + 0.75 * (0.5 + 0.5 * Math.cos(phase))
  const loud =
    effect === "beat" && profile && song !== null
      ? loudnessAt(profile, song)
      : null
  if (loud === null) {
    const look: [number, Rgb] =
      effect === "fixed"
        ? [1, base]
        : effect === "cycle"
          ? [1, turn(base, 25 * Math.sin(phase))]
          : [breathe, base]
    if (!hasOthers) return look
    const pal = palette(s, base)
    return i % pal.length === 0 ? look : [look[0], pal[i % pal.length]]
  }
  const b = listen(deck.id, text(s.track_url), profile!, kicks, song!, t)
  const [floor, fallMs] = beatShape(speed)
  const room = floor * (0.6 + 0.4 * b.energy)
  const fall = (since: number) =>
    since < 0 ? 0 : Math.max(0, 1 - since / fallMs)
  const pal = (!hasOthers && speed === "slow" ? [base] : palette(s, base)).map(
    vivid
  )
  if (speed === "fast") {
    const since = b.strobeFrom === null ? -1 : t - b.strobeFrom
    if (since >= 0 && since < STROBE_PERIOD_MS * STROBE_FLASHES)
      return (since + STROBE_PERIOD_MS / 6) % STROBE_PERIOD_MS <
        STROBE_PERIOD_MS / 3
        ? [1, [1, 1, 1]]
        : [room, pal[0]]
    if (t < b.flashUntil) return [1, [1, 1, 1]]
    const last = b.recent[b.recent.length - 1]
    const hit = last ? fall(t - last[0]) * last[1] : 0
    const bar = Math.floor(b.hits / 4)
    const pair = [pal[(2 * bar) % pal.length], pal[(2 * bar + 1) % pal.length]]
    const color = pair[(i + b.hits) % 2]
    const chased = n >= 3 && i === b.hits % n
    return [
      room + (1 - room) * hit,
      chased ? whiter(color, CHASE_WHITE * hit) : color,
    ]
  }
  const step = Math.floor(b.hits / (speed === "slow" ? 8 : 4))
  const hit =
    speed === "slow"
      ? Math.pow(loudnessAt(profile!, song! - i * WAVE_MS) ?? 0, 1.4)
      : Math.max(
          0,
          ...b.recent.map(
            ([at, strength]) => fall(t - at - i * CASCADE_MS) * strength
          )
        )
  return [room + (1 - room) * hit, pal[(i + step) % pal.length]]
}

/**
 * Drives a spot as its lamp of the deck's real-time area: the opacity of its glow (`beam`) follows
 * the brightness of each frame, and `--lamp`, set on the spot (`root`), the colour the lamp takes.
 */
export function useLiveLight<T extends HTMLElement>(
  deck: DeviceView | undefined,
  on: boolean,
  lamp: Lamp = { index: 0, count: 1 }
) {
  const el = useRef<T | null>(null)
  const root = useRef<HTMLDivElement | null>(null)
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
  const kicks = useQuery({
    queryKey: ["media-kicks", url],
    queryFn: () => mediaKicks(url!),
    enabled: on && effect === "beat" && !!url,
    staleTime: Infinity,
    refetchInterval: (q) => (q.state.data === null ? 2_000 : false),
    retry: false,
  }).data
  // What the frames read, kept fresh without starting the loop again.
  const now = useRef({ deck, s, profile, kicks, lamp })
  useEffect(() => {
    now.current = { deck, s, profile, kicks, lamp }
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
    let frame = 0
    const draw = () => {
      frame = requestAnimationFrame(draw)
      const node = el.current
      const { deck, s, profile, kicks, lamp } = now.current
      if (!node || !deck) return
      const t = performance.now()
      const h = heard.current
      const offset = num(s.light_offset) ?? 0
      const song = h ? h.position * 1000 + 500 + (t - h.at) - offset : null
      const [factor, rgb] = lampAt(deck, s, lamp, profile, kicks, song, t)
      const brightness = (num(s.light_brightness) ?? 70) / 100
      node.style.opacity = String(Math.min(1, 0.62 * factor * brightness))
      ;(root.current ?? node).style.setProperty("--lamp", css(rgb))
    }
    frame = requestAnimationFrame(draw)
    return () => cancelAnimationFrame(frame)
  }, [on])
  return { beam: el, root }
}
