/**
 * This browser as a speaker of Breezone: once the ambience page opened, it offers itself to the
 * server through its own WebSocket and plays what it is told, from anywhere (the table of this page
 * or of another screen, the app, a scenario, an automation). It plays two streams at once, each with
 * its own playlist and volume: deck A on the first, B on the second; they are mixed here, and the
 * spectrum of the mix is shown over the speakers.
 *
 * What it tells back is a `media.player` state: the server and every screen see what it plays.
 * A title may start at a point of it, at a speed, and on the point of the other stream: a scenario
 * then mixes like a DJ, on the beat.
 *
 * Kept in the browser: its id, and per stream the playlist, the title, the volume, the sound and
 * the speed; a page opened again finds them paused.
 */
import { useEffect, useState, useSyncExternalStore } from "react"
import { getAccessToken, mediaBoost } from "@/lib/api"
import { appUrl } from "@/lib/base"
import { lang } from "@/lib/i18n"
import scratchWorklet from "@/lib/scratch-worklet.js?url&no-inline"

export type Song = { url: string; title: string }

export type StreamView = {
  queue: Song[]
  /** The title playing or paused, from 1; null when none. */
  track: number | null
  playing: boolean
  /** Seconds, while a title is loaded. */
  position: number | null
  duration: number | null
  /** The last title that could not be read. */
  error: string | null
  volume: number
  muted: boolean
  /** The speed of playing: 1 as recorded. */
  rate: number
  /** The pitch kept whatever the speed (else it follows, as a record). */
  keepPitch: boolean
  /** Bass and treble, -10 to 10 as on speakers. */
  bass: number
  treble: number
}

export const STREAMS = 2
/** The range of the speed: from a quarter to three times as recorded (beyond, some browsers mute). */
export const RATE_MIN = 0.25
export const RATE_MAX = 3

/** A file of a video (its picture is shown behind the spectrum), from its name. */
export const VIDEO_EXT = /\.(mp4|m4v|mov|webm)$/i

export const isVideo = (url: string) => VIDEO_EXT.test(url.split(/[?#]/)[0])

const KEY = "breezone.player."

const EMPTY: StreamView = {
  queue: [],
  track: null,
  playing: false,
  position: null,
  duration: null,
  error: null,
  volume: 50,
  muted: false,
  rate: 1,
  keepPitch: true,
  bass: 0,
  treble: 0,
}

type Kept = Pick<
  StreamView,
  "queue" | "track" | "volume" | "rate" | "keepPitch" | "bass" | "treble"
>

const within = (v: unknown, min: number, max: number, or: number) =>
  typeof v === "number" && Number.isFinite(v)
    ? Math.min(max, Math.max(min, v))
    : or

function stored(stream: number): Kept {
  try {
    const raw = localStorage.getItem(`${KEY}stream.${stream}`)
    if (!raw) return EMPTY
    const v = JSON.parse(raw) as Partial<StreamView>
    const queue = Array.isArray(v.queue)
      ? v.queue.filter(
          (s): s is Song =>
            !!s && typeof s.url === "string" && typeof s.title === "string"
        )
      : []
    const track =
      typeof v.track === "number" && v.track >= 1 && v.track <= queue.length
        ? v.track
        : null
    return {
      queue,
      track,
      volume: within(v.volume, 0, 100, EMPTY.volume),
      rate: within(v.rate, RATE_MIN, RATE_MAX, 1),
      keepPitch: v.keepPitch !== false,
      bass: within(v.bass, -10, 10, 0),
      treble: within(v.treble, -10, 10, 0),
    }
  } catch {
    return EMPTY
  }
}

function keep(stream: number, v: StreamView) {
  try {
    const kept: Kept = {
      queue: v.queue,
      track: v.track,
      volume: v.volume,
      rate: v.rate,
      keepPitch: v.keepPitch,
      bass: v.bass,
      treble: v.treble,
    }
    localStorage.setItem(`${KEY}stream.${stream}`, JSON.stringify(kept))
  } catch {
    // Without storage the playlist is only forgotten when the page closes.
  }
}

/** The id this browser keeps as a speaker: the same device of Breezone from one visit to the next. */
function playerId(): string {
  try {
    const known = localStorage.getItem(`${KEY}id`)
    if (known && /^[A-Za-z0-9-]{8,64}$/.test(known)) return known
    const id = crypto.randomUUID()
    localStorage.setItem(`${KEY}id`, id)
    return id
  } catch {
    return crypto.randomUUID()
  }
}

/** A name telling this browser among the speakers: « Navigateur · Mac ». */
function playerName(): string {
  const ua = navigator.userAgent
  const os = /iPhone/.test(ua)
    ? "iPhone"
    : /iPad/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1)
      ? "iPad"
      : /Android/.test(ua)
        ? "Android"
        : /Mac/.test(ua)
          ? "Mac"
          : /Windows/.test(ua)
            ? "Windows"
            : /Linux/.test(ua)
              ? "Linux"
              : ""
  return os ? `Navigateur · ${os}` : "Navigateur"
}

/* ---------- The playlist of a stream: what each command does to it ---------- */

/** A playlist and the title in it, as commands change them (the player follows). */
export type Playlist = { queue: Song[]; track: number | null }

/** Where a command leaves the playlist, and the title to start (from 1), if any. */
export type Change = Playlist & { start?: number; stop?: boolean }

export function edit(
  p: Playlist,
  action: string,
  params: Record<string, unknown>,
  playing: boolean
): Change | null {
  const n = (k: string) =>
    typeof params[k] === "number" ? Math.round(params[k]) : 0
  const song = (): Song | null =>
    typeof params.url === "string" && params.url
      ? {
          url: params.url,
          title:
            typeof params.title === "string" && params.title
              ? params.title
              : (params.url.split("/").pop() ?? params.url),
        }
      : null
  switch (action) {
    case "play_url": {
      const s = song()
      return s ? { queue: [s], track: 1, start: 1 } : null
    }
    case "queue_url": {
      const s = song()
      if (!s) return null
      const queue = [...p.queue, s]
      // Played at once when nothing plays.
      return playing
        ? { queue, track: p.track }
        : { queue, track: queue.length, start: queue.length }
    }
    case "insert_url": {
      const s = song()
      if (!s) return null
      const at = Math.min(Math.max(1, n("position")), p.queue.length + 1)
      const queue = [...p.queue]
      queue.splice(at - 1, 0, s)
      const track = p.track && p.track >= at ? p.track + 1 : p.track
      return playing ? { queue, track } : { queue, track: at, start: at }
    }
    case "play_track": {
      const t = n("track")
      return t >= 1 && t <= p.queue.length
        ? { queue: p.queue, track: t, start: t }
        : null
    }
    case "next":
      return p.track && p.track < p.queue.length
        ? { queue: p.queue, track: p.track + 1, start: p.track + 1 }
        : null
    case "remove_track": {
      const t = n("track")
      if (t < 1 || t > p.queue.length) return null
      const queue = p.queue.filter((_, i) => i !== t - 1)
      if (p.track === t) return { queue, track: null, stop: true }
      return { queue, track: p.track && p.track > t ? p.track - 1 : p.track }
    }
    case "move_track": {
      const t = n("track")
      const to = n("to")
      if (t < 1 || t > p.queue.length || to < 1 || to > p.queue.length)
        return null
      const queue = [...p.queue]
      const [moved] = queue.splice(t - 1, 1)
      queue.splice(to - 1, 0, moved)
      let current = p.track
      if (current === t) current = to
      else if (current) {
        if (t < current && to >= current) current -= 1
        else if (t > current && to <= current) current += 1
      }
      return { queue, track: current }
    }
    case "clear_queue":
      return { queue: [], track: null, stop: true }
    default:
      return null
  }
}

/* ---------- The players: one media element per stream, mixed here ---------- */

type Player = {
  /** A video element: it plays songs and videos alike (the picture of a video is drawn on the page). */
  audio: HTMLVideoElement
  /** The title as the element plays it, silenced while the hand scratches the record. */
  dry: GainNode | null
  /** Raises a song too quiet (a video, an old recording) to the loudness of the others. */
  boost: GainNode | null
  gain: GainNode | null
  bass: BiquadFilterNode | null
  treble: BiquadFilterNode | null
  view: StreamView
  /** A title waiting, ready, to start when another stream reaches a point; or, once started,
   * held on the beat of the other (`locked`). */
  cue: ReturnType<typeof setInterval> | null
  locked: boolean
  /** Until when (clock of the sound) its level, and its basses and trebles, move on their own. */
  fadeEnd: number
  /** The fullest level of its fade, from or to (0 … 1): what it plays of it shows the mix. */
  fadeTop: number
  eqEnd: number
}

/** Where a title starts (s), and the point of another stream it starts on, if any. */
type Start = {
  from?: number
  /** Out of silence: it rises to its volume over that time (ms). */
  fadeMs?: number
  sync?: {
    stream: number
    atMs: number
    /** Once started, it fades to its volume, the other stream to its own, over `fadeMs`. */
    fadeMs?: number
    volume?: number
    otherVolume?: number
  }
}

/** How a stream's level goes from where it is to where it is asked, along the time (0 → 1). */
type Shape = "line" | "in" | "out" | "blendIn" | "blendOut" | "rise"

const SHAPES: Record<Exclude<Shape, "line">, (x: number) => number> = {
  // A short crossfade: a quarter of a sine each, the two together keep the loudness.
  in: (x) => Math.sin((x * Math.PI) / 2),
  out: (x) => 1 - Math.cos((x * Math.PI) / 2),
  // Out of silence, slow at first as the ear hears it (about -12 dB halfway).
  rise: (x) => x * x,
  // A DJ's blend: the stream coming rises to a part of its level in the first phrase and stays
  // there, under the other, both playing together; it takes the rest after the swap of the basses,
  // halfway…
  blendIn: (x) =>
    x < 0.3
      ? BLEND_HOLD * Math.sin((x / 0.3) * (Math.PI / 2))
      : x < 0.5
        ? BLEND_HOLD
        : BLEND_HOLD +
          (1 - BLEND_HOLD) *
            Math.sin((Math.min(1, (x - 0.5) / 0.15) * Math.PI) / 2),
  // …while the one going stays whole until the swap, then steps back as the other steps up, lower
  // still than that one held (two kicks on the beat add up), and goes in the last phrase.
  blendOut: (x) =>
    x < 0.5
      ? 0
      : x < 0.65
        ? (1 - BLEND_TAIL) * Math.sin(((x - 0.5) / 0.15) * (Math.PI / 2))
        : x < 0.85
          ? 1 - BLEND_TAIL
          : 1 -
            BLEND_TAIL +
            BLEND_TAIL * Math.sin(((x - 0.85) / 0.15) * (Math.PI / 2)),
}
/** Where the stream coming holds under the other, before the swap (about -6 dB). */
const BLEND_HOLD = 0.5
/** Where the stream going stays under the other, after the swap (about -12 dB). */
const BLEND_TAIL = 0.25
/** From that long, a crossfade is a DJ's blend (and its basses and trebles swap halfway). */
const BLEND_S = 6

/** Takes a stream to a volume over a time (s), on the clock of the sound, along a shape. */
function fadeTo(
  i: number,
  volume: number,
  seconds: number,
  shape: Shape = "line"
) {
  const p = player(i)
  p.view = { ...p.view, volume: within(volume, 0, 100, p.view.volume) }
  if (p.gain && context && seconds > 0) {
    const g = p.gain.gain
    const now = context.currentTime
    const [from, to] = [g.value, level(p)]
    p.fadeEnd = now + seconds
    p.fadeTop = Math.max(from, to)
    g.cancelScheduledValues(now)
    if (shape === "line") {
      g.setValueAtTime(from, now)
      g.linearRampToValueAtTime(to, now + seconds)
    } else {
      const f = SHAPES[shape]
      const curve = new Float32Array(64).map(
        (_, k) => from + (to - from) * f(k / 63)
      )
      g.setValueCurveAtTime(curve, now, seconds)
    }
  } else apply(p)
  update(i, {})
}

let context: AudioContext | null = null
let mix: GainNode | null = null
/** The mix of the streams, heard: the spectrum shown over the speakers. */
let analyser: AnalyserNode | null = null
const players: Player[] = []
const listeners = new Set<() => void>()
let connected = false
/** A command came while the browser refused to start the sound (no gesture on the page yet). */
let blocked = false
/** Another tab of this browser took the speaker: this one keeps quiet until asked to play here. */
let replaced = false

function emit() {
  for (const l of listeners) l()
}

/** The sound of a source on the page: a path of the server under the app's path. */
const source = (url: string) => (url.startsWith("/") ? appUrl(url) : url)

const DB = 1.2

function level(p: Player) {
  return p.view.muted ? 0 : p.view.volume / 100
}

function apply(p: Player) {
  p.audio.defaultPlaybackRate = p.view.rate
  p.audio.playbackRate = p.view.rate
  p.audio.preservesPitch = p.view.keepPitch
  if (p.bass) p.bass.gain.value = p.view.bass * DB
  if (p.treble) p.treble.gain.value = p.view.treble * DB
  if (p.gain && context)
    p.gain.gain.setTargetAtTime(level(p), context.currentTime, 0.05)
  else if (!p.gain) p.audio.volume = Math.min(1, level(p))
}

/** The audio graph of a stream, made when it first plays: filters, its gain, then the mix. */
function connect(p: Player) {
  if (p.gain) return
  const Ctx =
    window.AudioContext ??
    (window as unknown as { webkitAudioContext?: typeof AudioContext })
      .webkitAudioContext
  if (!Ctx) return
  context ??= new Ctx()
  if (!mix) {
    mix = context.createGain()
    analyser = context.createAnalyser()
    analyser.fftSize = 512
    analyser.smoothingTimeConstant = 0.75
    // A song raised, or both decks loud at once, never clips: the peaks are held under full scale.
    const limiter = context.createDynamicsCompressor()
    limiter.threshold.value = -1
    limiter.knee.value = 0
    limiter.ratio.value = 20
    limiter.attack.value = 0.002
    limiter.release.value = 0.1
    mix.connect(limiter).connect(analyser).connect(context.destination)
  }
  const node = context.createMediaElementSource(p.audio)
  p.dry = context.createGain()
  p.bass = context.createBiquadFilter()
  p.bass.type = "lowshelf"
  p.bass.frequency.value = 200
  p.treble = context.createBiquadFilter()
  p.treble.type = "highshelf"
  p.treble.frequency.value = 3000
  p.boost = context.createGain()
  p.gain = context.createGain()
  p.gain.gain.value = level(p)
  // The gain alone sets the level from now on.
  p.audio.volume = 1
  node
    .connect(p.dry)
    .connect(p.bass)
    .connect(p.treble)
    .connect(p.boost)
    .connect(p.gain)
    .connect(mix)
  apply(p)
}

function wake(p: Player) {
  connect(p)
  if (context?.state === "suspended") void context.resume()
}

function update(i: number, patch: Partial<StreamView>, store = true) {
  const p = player(i)
  p.view = { ...p.view, ...patch }
  if (store) keep(i, p.view)
  emit()
  tell()
}

function play(i: number) {
  const p = player(i)
  wake(p)
  p.audio.play().then(
    () => {
      if (blocked) {
        blocked = false
        emit()
      }
    },
    (e: unknown) => {
      update(i, { playing: false }, false)
      if (e instanceof DOMException && e.name === "NotAllowedError") {
        blocked = true
        emit()
      }
    }
  )
}

/** Plays a stream from silence up to its volume over a time (s). */
function riseIn(i: number, seconds: number) {
  const p = player(i)
  wake(p)
  if (p.gain && context) {
    const g = p.gain.gain
    const now = context.currentTime
    const to = level(p)
    g.cancelScheduledValues(now)
    g.setValueCurveAtTime(
      new Float32Array(64).map((_, k) => to * SHAPES.rise(k / 63)),
      now,
      seconds
    )
    p.fadeEnd = now + seconds
    p.fadeTop = to
  }
  play(i)
}

/** A title sent ahead that has not started that long after its point starts where it is due;
 * later still, from its start point (the other stream jumped). */
const LATE_S = 4

function uncue(p: Player) {
  if (p.cue) clearInterval(p.cue)
  p.cue = null
  p.locked = false
  if (p.audio.playbackRate !== p.view.rate) p.audio.playbackRate = p.view.rate
}

/** Plays a title of the playlist (from 1), from its start or a point of it; or loads it, paused
 * there, to start exactly when another stream reaches a point (both then run on the beat). */
/** Raises the song a stream loads by what the server says it lacks (0 for most), once known: the
 * first time, the server works it out in a few seconds. */
function raise(p: Player, url: string) {
  const set = (db: number) => {
    if (p.boost && context)
      p.boost.gain.setTargetAtTime(10 ** (db / 20), context.currentTime, 0.05)
  }
  set(0)
  if (!url.includes("/media/")) return
  const still = () => p.audio.src.endsWith(source(url))
  const ask = (tries: number) =>
    mediaBoost(url)
      .then((db) => {
        if (!still()) return
        if (db !== null) set(db)
        else if (tries > 0) setTimeout(() => ask(tries - 1), 2000)
      })
      .catch(() => {})
  void ask(15)
}

function start(i: number, track: number, at: Start = {}) {
  const p = player(i)
  const song = p.view.queue[track - 1]
  if (!song) return
  uncue(p)
  p.audio.src = source(song.url)
  raise(p, song.url)
  const from = Math.max(0, at.from ?? 0)
  p.audio.currentTime = from
  // Some browsers forget a position given before the title is known.
  if (from > 0)
    p.audio.addEventListener(
      "loadedmetadata",
      () => {
        if (p.audio.currentTime < from - 0.05) p.audio.currentTime = from
      },
      { once: true }
    )
  apply(p)
  update(i, { track, position: from, duration: null, error: null })
  const sync = at.sync
  if (!sync || sync.stream === i || sync.stream < 0 || sync.stream >= STREAMS)
    return at.fadeMs ? riseIn(i, at.fadeMs / 1000) : play(i)
  wake(p)
  // A new source pauses the title it replaces without telling: told here, or the server would
  // take the title waiting for one playing.
  p.audio.pause()
  update(i, { playing: false })
  p.audio.load()
  p.audio.currentTime = from
  const other = player(sync.stream)
  const fading = sync.volume !== undefined
  // Silent until its point, when it fades in.
  if (fading && p.gain) p.gain.gain.value = 0
  const late = () =>
    (other.audio.currentTime - sync.atMs / 1000) / other.view.rate
  const go = () => {
    uncue(p)
    // Asked a little before its point, by the time it takes to sound; late, where it would be by
    // now: on the beat either way.
    const behind = late() + startDelay
    const set = Math.max(0, from + behind * p.view.rate)
    if (behind < LATE_S) p.audio.currentTime = set
    play(i)
    const seconds = fading ? (sync.fadeMs ?? 0) / 1000 : 0
    if (fading) {
      const blend = seconds >= BLEND_S
      fadeTo(i, sync.volume!, seconds, blend ? "blendIn" : "in")
      if (sync.otherVolume !== undefined) {
        fadeTo(
          sync.stream,
          sync.otherVolume,
          seconds,
          blend ? "blendOut" : "out"
        )
        if (blend) swapEq(p, other, seconds)
      }
    }
    // Locked on the other all along the mix, both playing together.
    if (behind < LATE_S)
      lock(p, other, set, () => from + late() * p.view.rate, seconds)
  }
  p.cue = setInterval(() => {
    if (!other.view.playing) return
    const left = -late() - startDelay
    if (left <= 0) go()
    else if (left < 0.05) {
      uncue(p)
      p.cue = setTimeout(go, left * 1000) as unknown as ReturnType<
        typeof setInterval
      >
    }
  }, 20)
}

/** Below that, the basses of the other stream go: two basslines together only blur. */
const BASS_CUT_DB = -18
/** The trebles of the stream not leading, softened: it stays behind the other, not over it. */
const TREBLE_CUT_DB = -6

/** The basses and trebles swapped halfway through a long mix, as a DJ does with the EQ: the
 * stream coming plays without its basses, its trebles softened, until then; the one going loses
 * its basses then, and its trebles little by little until it is out. */
function swapEq(p: Player, other: Player, seconds: number) {
  if (!context || !p.bass || !other.bass || !p.treble || !other.treble) return
  const now = context.currentTime
  const half = now + seconds / 2
  const end = now + seconds
  p.eqEnd = end
  other.eqEnd = end + 0.5
  const b = p.bass.gain
  b.cancelScheduledValues(now)
  b.setValueAtTime(BASS_CUT_DB, now)
  b.setValueAtTime(BASS_CUT_DB, half)
  b.linearRampToValueAtTime(p.view.bass * DB, half + 0.25)
  const t = p.treble.gain
  t.cancelScheduledValues(now)
  t.setValueAtTime(p.view.treble * DB + TREBLE_CUT_DB, now)
  t.setValueAtTime(p.view.treble * DB + TREBLE_CUT_DB, now + seconds * 0.35)
  t.linearRampToValueAtTime(p.view.treble * DB, half)
  const o = other.bass.gain
  o.cancelScheduledValues(now)
  o.setValueAtTime(other.view.bass * DB, half)
  o.linearRampToValueAtTime(BASS_CUT_DB, half + 0.25)
  const ot = other.treble.gain
  ot.cancelScheduledValues(now)
  ot.setValueAtTime(other.view.treble * DB, half)
  ot.linearRampToValueAtTime(other.view.treble * DB + TREBLE_CUT_DB, end)
  // Its basses and trebles back once out of the mix, for what it plays next.
  o.setValueAtTime(other.view.bass * DB, end + 0.5)
  ot.setValueAtTime(other.view.treble * DB, end + 0.5)
}

/** How long a title takes to sound once asked to play (s), learnt from the starts before. */
let startDelay = 0.04
/** How long a title sent ahead stays locked on the other stream once started (ms). */
const LOCK_MS = 3000

/** Keeps a title just started on the beat of the other stream: a lead or a lag is caught up by
 * playing it a little slower or faster for a moment (unheard), not by a jump. `due`: where it
 * should be now. */
function lock(
  p: Player,
  other: Player,
  set: number,
  due: () => number,
  mixing: number
) {
  const until = performance.now() + Math.max(LOCK_MS, mixing * 1000 + 1000)
  let learnt = false
  p.locked = true
  p.cue = setInterval(() => {
    if (p.audio.paused || !other.view.playing || performance.now() > until)
      return uncue(p)
    if (p.audio.currentTime <= set) return
    const behind = (due() - p.audio.currentTime) / p.view.rate
    if (!learnt) {
      learnt = true
      startDelay = Math.min(0.25, Math.max(0, startDelay + behind / 2))
    }
    const nudge = Math.max(-0.04, Math.min(0.04, behind / 0.5))
    p.audio.playbackRate =
      p.view.rate * (1 + (Math.abs(behind) > 0.005 ? nudge : 0))
  }, 100)
}

/** The title chosen is loaded (a page opened again has it, paused, at its start). */
function loaded(p: Player) {
  const song = p.view.track ? p.view.queue[p.view.track - 1] : null
  return !!song && p.audio.src !== "" && p.audio.src.endsWith(source(song.url))
}

function player(i: number): Player {
  const known = players[i]
  if (known) return known
  const audio = document.createElement("video")
  audio.preload = "auto"
  audio.playsInline = true
  const p: Player = {
    audio,
    gain: null,
    bass: null,
    treble: null,
    view: { ...EMPTY, ...stored(i) },
    cue: null,
    locked: false,
    fadeEnd: 0,
    fadeTop: 0,
    eqEnd: 0,
    dry: null,
    boost: null,
  }
  players[i] = p
  apply(p)
  const set = (patch: Partial<StreamView>) => update(i, patch, false)
  audio.addEventListener("play", () => set({ playing: true, error: null }))
  audio.addEventListener("pause", () => set({ playing: false }))
  audio.addEventListener("timeupdate", () => {
    p.view = { ...p.view, position: audio.currentTime }
    emit()
  })
  audio.addEventListener("durationchange", () =>
    set({ duration: Number.isFinite(audio.duration) ? audio.duration : null })
  )
  audio.addEventListener("ended", () => {
    const v = p.view
    if (v.track && v.track < v.queue.length) start(i, v.track + 1)
    else set({ playing: false })
  })
  audio.addEventListener("error", () => {
    const v = p.view
    const title = v.track ? v.queue[v.track - 1]?.title : null
    set({ playing: false, error: title ?? "?" })
  })
  return p
}

/** A command of the server for a stream. */
export function command(action: string, params: Record<string, unknown>) {
  const i = typeof params.stream === "number" ? params.stream : 0
  if (i < 0 || i >= STREAMS) return
  const p = player(i)
  // Any command but the volume cancels a title waiting for its point.
  if (action !== "set" || params.playing !== undefined) uncue(p)
  if (typeof params.rate === "number") {
    p.view = {
      ...p.view,
      rate: within(params.rate / 100, RATE_MIN, RATE_MAX, 1),
    }
    apply(p)
    update(i, {})
  }
  const v = p.view
  switch (action) {
    case "set": {
      const patch: Partial<StreamView> = {}
      if (typeof params.volume === "number")
        patch.volume = within(params.volume, 0, 100, v.volume)
      if (typeof params.muted === "boolean") patch.muted = params.muted
      if (Object.keys(patch).length) {
        p.view = { ...v, ...patch }
        apply(p)
        update(i, {})
      }
      if (params.playing === true) {
        if (v.playing) return
        if (!v.queue.length) return
        if (!v.track) return start(i, 1)
        if (!loaded(p)) return start(i, v.track)
        play(i)
      } else if (params.playing === false) p.audio.pause()
      return
    }
    case "previous":
      if (!v.track) return
      if ((v.position ?? 0) > 3 || v.track === 1) {
        p.audio.currentTime = 0
        return
      }
      return start(i, v.track - 1)
    case "seek":
      if (loaded(p) && typeof params.position === "number")
        p.audio.currentTime = Math.max(0, params.position)
      return
    case "tone":
      p.view = {
        ...v,
        bass: within(params.bass, -10, 10, v.bass),
        treble: within(params.treble, -10, 10, v.treble),
      }
      apply(p)
      update(i, {})
      return
  }
  const change = edit(
    { queue: v.queue, track: v.track },
    action,
    params,
    v.playing
  )
  if (!change) return
  if (change.stop) {
    p.audio.pause()
    p.audio.removeAttribute("src")
  }
  update(i, {
    queue: change.queue,
    track: change.track,
    ...(change.stop ? { position: null, duration: null } : {}),
  })
  if (!change.start) return
  const ms = (k: string) =>
    typeof params[k] === "number" ? (params[k] as number) : null
  const from = action === "play_url" ? (ms("start_ms") ?? 0) / 1000 : 0
  const stream = ms("sync_stream")
  const atMs = ms("sync_at_ms")
  start(i, change.start, {
    from,
    fadeMs:
      action === "play_url" && stream === null
        ? (ms("fade_ms") ?? undefined)
        : undefined,
    sync:
      action === "play_url" && stream !== null && atMs !== null
        ? {
            stream,
            atMs,
            fadeMs: ms("fade_ms") ?? undefined,
            volume: ms("volume") ?? undefined,
            otherVolume: ms("other_volume") ?? undefined,
          }
        : undefined,
  })
}

/* ---------- The link with the server ---------- */

const id = playerId()
let socket: WebSocket | null = null
let started = false
let told = ""
let telling: ReturnType<typeof setTimeout> | undefined

/** The state of a stream, as a speaker tells it: its position to the millisecond, as it is sent
 * (the server dates it). */
function streamState(p: Player) {
  const v = p.view
  const song = v.track ? v.queue[v.track - 1] : null
  const loadedNow = v.position !== null && p.audio.src !== ""
  return {
    playing: v.playing,
    volume: v.volume,
    muted: v.muted,
    source: "music",
    title: song?.title ?? null,
    track_url: song?.url ?? null,
    queue: v.queue.map((s) => s.title),
    queue_kinds: v.queue.map((s) => (isVideo(s.url) ? "video" : "audio")),
    track: v.track,
    track_position: v.position !== null ? Math.floor(v.position) : null,
    track_duration: v.duration !== null ? Math.round(v.duration) : null,
    track_position_ms: loadedNow
      ? Math.round(p.audio.currentTime * 1000)
      : null,
    rate: Math.round(v.rate * 100),
    bass: v.bass,
    treble: v.treble,
  }
}

/** What this browser plays, told to the server (at most every half second, and only what changed;
 * every second while it plays, so that the position follows). */
function tell() {
  if (telling) return
  telling = setTimeout(() => {
    telling = undefined
    if (replaced || socket?.readyState !== WebSocket.OPEN) return
    const streams = Array.from({ length: STREAMS }, (_, i) =>
      streamState(player(i))
    )
    const on = streams.find((s) => s.playing) ?? streams[0]
    const state = {
      playing: streams.some((s) => s.playing),
      volume: Math.max(...streams.map((s) => s.volume)),
      source: "music",
      title: on.title,
      track_url: on.track_url,
      stream_states: streams,
    }
    const text = JSON.stringify(state)
    if (text === told) return
    told = text
    socket.send(JSON.stringify({ type: "player_state", id, state }))
  }, 500)
}

/** Offers this browser as a speaker on the link (a tab that offers takes it from the others). */
function offer(ws: WebSocket) {
  ws.send(
    JSON.stringify({ type: "player", id, name: playerName(), streams: STREAMS })
  )
  connected = true
  told = ""
  emit()
  tell()
}

/** Stops every stream here, the music kept: another tab plays it now. */
function silence() {
  players.forEach((p, i) => {
    uncue(p)
    p.audio.pause()
    p.view = { ...p.view, playing: false }
    keep(i, p.view)
  })
}

function link() {
  if (socket) return
  let attempt = 0
  const open = async () => {
    const token = await getAccessToken()
    if (!token) return retry()
    const proto = location.protocol === "https:" ? "wss" : "ws"
    const ws = new WebSocket(`${proto}://${location.host}${appUrl("/api/ws")}`)
    socket = ws
    ws.onopen = () =>
      ws.send(JSON.stringify({ type: "auth", token, lang: lang() }))
    ws.onmessage = (e) => {
      if (typeof e.data !== "string" || e.data === "pong") return
      const msg = JSON.parse(e.data) as {
        type: string
        player?: string
        action?: string
        params?: Record<string, unknown>
      }
      if (msg.type === "hello") {
        attempt = 0
        if (!replaced) offer(ws)
      } else if (msg.type === "player_replaced" && msg.player === id) {
        replaced = true
        connected = false
        silence()
        emit()
      } else if (msg.type === "player_act" && msg.player === id && msg.action)
        command(msg.action, msg.params ?? {})
    }
    ws.onclose = () => {
      socket = null
      connected = false
      emit()
      retry()
    }
    ws.onerror = () => ws.close()
  }
  const retry = () => {
    setTimeout(open, Math.min(30_000, 1000 * 2 ** attempt++))
  }
  void open()
  // The position follows on the other screens, and the lights on the beat.
  setInterval(() => {
    if (players.some((p) => p.view.playing)) tell()
  }, 1000)
}

/** A gesture on the page lets the browser start the sound that commands ask for. */
function unlockOnGesture() {
  const unlock = () => {
    if (context?.state === "suspended") void context.resume()
    if (blocked) {
      blocked = false
      emit()
    }
  }
  window.addEventListener("pointerdown", unlock, { capture: true })
  window.addEventListener("keydown", unlock, { capture: true })
}

export const webPlayer = {
  id,
  /** Offers this browser as a speaker (once; it stays while the page is open). */
  start() {
    if (started || typeof window === "undefined") return
    started = true
    for (let i = 0; i < STREAMS; i++) player(i)
    unlockOnGesture()
    link()
  },
  /** Takes the speaker back from the tab that took it. */
  playHere() {
    if (!replaced) return
    replaced = false
    if (socket?.readyState === WebSocket.OPEN) offer(socket)
    else emit()
  },
  subscribe(l: () => void) {
    listeners.add(l)
    return () => listeners.delete(l)
  },
  stream(i: number): StreamView {
    return player(i).view
  },
  /** What a stream sounds like right now, while a mix moves it on its own: still fading (its
   * volume says where it goes, not where it is), and its basses and trebles as heard (-10 … 10). */
  live(i: number): Live {
    const p = player(i)
    const now = context?.currentTime ?? 0
    const tone = (f: BiquadFilterNode | null, set: number) =>
      f && now < p.eqEnd
        ? Math.max(-10, Math.min(10, Math.round(f.gain.value / DB)))
        : set
    return {
      fading: now < p.fadeEnd,
      bass: tone(p.bass, p.view.bass),
      treble: tone(p.treble, p.view.treble),
    }
  },
  /** Where a crossfader would be (0: A … 100: B) while this browser fades its two streams by
   * itself, from what each plays of its volume now; null when none fades. */
  mixing(): number | null {
    const now = context?.currentTime ?? 0
    const [a, b] = [player(0), player(1)]
    if (now >= a.fadeEnd && now >= b.fadeEnd) return null
    const part = (p: Player) => {
      if (!p.view.playing || !p.gain) return 0
      if (now >= p.fadeEnd) return level(p) > 0 ? 1 : 0
      return p.fadeTop > 0 ? Math.min(1, p.gain.gain.value / p.fadeTop) : 0
    }
    const [pa, pb] = [part(a), part(b)]
    return pa + pb > 0 ? Math.round((100 * pb) / (pa + pb)) : null
  },
  /** The speed of playing (1 as recorded), and whether the pitch stays: set here only. */
  setSpeed(i: number, change: { rate?: number; keepPitch?: boolean }) {
    const p = player(i)
    p.view = {
      ...p.view,
      rate: within(change.rate, RATE_MIN, RATE_MAX, p.view.rate),
      keepPitch: change.keepPitch ?? p.view.keepPitch,
    }
    apply(p)
    update(i, {})
  },
}

/** A video playing here, its picture ready to draw: its stream and how much of the mix it makes
 * (0 … 1, the other stream's video taking the rest). */
export type Picture = {
  stream: number
  element: HTMLVideoElement
  share: number
}

/** The videos playing here, the one heard most first (a song of the other stream takes its share). */
export function localPictures(): Picture[] {
  const heard = players.map((p) => {
    if (!p.view.playing) return 0
    if (!p.gain) return level(p)
    return p.gain.gain.value
  })
  const total = heard.reduce((a, b) => a + b, 0)
  return players
    .map((p, stream) => {
      const song = p.view.track ? p.view.queue[p.view.track - 1] : null
      const share = total > 0 ? heard[stream] / total : 0
      return song &&
        isVideo(song.url) &&
        p.view.playing &&
        p.audio.videoWidth > 0
        ? { stream, element: p.audio, share }
        : null
    })
    .filter((x): x is Picture => x !== null)
    .sort((a, b) => b.share - a.share)
}

let bins: Uint8Array<ArrayBuffer> | null = null

/** The mix of the streams playing here, in `columns` bands from the bass to the treble (0 to 1);
 * null when none plays. */
export function localSpectrum(columns: number): number[] | null {
  if (!analyser || !players.some((p) => p.view.playing)) return null
  const a = analyser
  if (bins?.length !== a.frequencyBinCount)
    bins = new Uint8Array(a.frequencyBinCount)
  a.getByteFrequencyData(bins)
  // Bands spread as the ear hears, about 40 Hz to 16 kHz.
  const hz = a.context.sampleRate / a.fftSize
  const low = Math.max(1, 40 / hz)
  const high = Math.min(bins.length - 1, 16000 / hz)
  const out = new Array<number>(columns).fill(0)
  for (let i = 0; i < columns; i++) {
    const from = Math.floor(low * (high / low) ** (i / columns))
    const to = Math.max(
      from + 1,
      Math.floor(low * (high / low) ** ((i + 1) / columns))
    )
    let peak = 0
    for (let b = from; b < to; b++) peak = Math.max(peak, bins[b])
    out[i] = peak / 255
  }
  return out
}

export type Live = { fading: boolean; bass: number; treble: number }

const LIVE_MS = 150

/* ---------- Scratching: the record under the hand ---------- */

/** Once let go, how long the record runs on its own while the element goes where it was left (s). */
const SCRATCH_LEAD_S = 0.2
/** How long the voices cross over, on the hand and back (s). */
const SCRATCH_XFADE_S = 0.02

type Scratch = {
  node: AudioWorkletNode
  out: GainNode
  /** The title decoded for it, and where the hand took the record (s of the title). */
  url: string
  from: number
  /** Where the record is under the hand (s), as the voice last said. */
  at: number
  playing: boolean
  active: boolean
}

let scratchModule: Promise<void> | null = null
const scratches: (Scratch | null)[] = []
/** The title of each stream being decoded or decoded for scratching: its address, and the voice
 * ready once it is. */
const decoding: ({ url: string; ready: Promise<Scratch | null> } | null)[] = []

function scratchVoice(i: number, url: string): Promise<Scratch | null> {
  const known = decoding[i]
  if (known?.url === url) return known.ready
  const p = player(i)
  const ctx = context
  if (!ctx || !p.bass || !ctx.audioWorklet) return Promise.resolve(null)
  scratchModule ??= ctx.audioWorklet.addModule(scratchWorklet).catch((e) => {
    scratchModule = null
    throw e
  })
  const ready = (async () => {
    await scratchModule
    const bytes = await (await fetch(source(url))).arrayBuffer()
    const audio = await ctx.decodeAudioData(bytes)
    // Mono is enough under the hand, and takes half the memory.
    const data = new Float32Array(audio.length)
    for (let c = 0; c < audio.numberOfChannels; c++) {
      const ch = audio.getChannelData(c)
      for (let k = 0; k < data.length; k++)
        data[k] += ch[k] / audio.numberOfChannels
    }
    const old = scratches[i]
    old?.node.disconnect()
    old?.out.disconnect()
    const node = new AudioWorkletNode(ctx, "breezone-scratch", {
      numberOfInputs: 0,
      outputChannelCount: [2],
    })
    const out = ctx.createGain()
    out.gain.value = 0
    node.connect(out).connect(p.bass!)
    node.port.postMessage({ data, rate: audio.sampleRate }, [data.buffer])
    const voice: Scratch = {
      node,
      out,
      url,
      from: 0,
      at: 0,
      playing: false,
      active: false,
    }
    node.port.onmessage = (e) => {
      voice.at = e.data as number
    }
    scratches[i] = voice
    return voice
  })().catch((e) => {
    console.warn("Breezone: the record cannot be scratched", e)
    // Tried again at the next touch, not given up for good.
    if (decoding[i]?.ready === ready) decoding[i] = null
    return null
  })
  decoding[i] = { url, ready }
  return ready
}

/** The title a stream plays here, when it can be scratched (loaded, not waiting for a point). */
function scratchable(i: number) {
  const p = player(i)
  const song = p.view.track ? p.view.queue[p.view.track - 1] : null
  // A title held on the beat of the other can be: the hand takes it off the beat.
  return song && loaded(p) && (!p.cue || p.locked) && context ? song.url : null
}

/** The record of a stream of this browser under the hand. */
export const scratch = {
  /** Decodes the title beforehand (the hand coming near), so that the first touch is heard. */
  prepare(i: number) {
    const url = scratchable(i)
    if (url) void scratchVoice(i, url)
  },
  /** The hand takes the record: true when it is heard (else the deck moves as before). */
  begin(i: number): boolean {
    const url = scratchable(i)
    const voice = scratches[i]
    const p = player(i)
    if (!url) return false
    if (!voice || voice.url !== url || !context || !p.dry) {
      void scratchVoice(i, url)
      return false
    }
    if (p.locked) uncue(p)
    const now = context.currentTime
    voice.from = p.audio.currentTime
    voice.at = voice.from
    voice.playing = !p.audio.paused
    voice.active = true
    voice.node.port.postMessage({ start: voice.from })
    p.dry.gain.cancelScheduledValues(now)
    p.dry.gain.setTargetAtTime(0, now, SCRATCH_XFADE_S / 3)
    voice.out.gain.cancelScheduledValues(now)
    voice.out.gain.setTargetAtTime(1, now, SCRATCH_XFADE_S / 3)
    return true
  },
  /** The hand moved the record that much from where it took it (s of the title). */
  move(i: number, seconds: number) {
    const voice = scratches[i]
    if (voice?.active)
      voice.node.port.postMessage({ target: voice.from + seconds })
  },
  /** The hand lets the record go: it runs on from there if the deck plays, else stays. */
  end(i: number) {
    const voice = scratches[i]
    const p = player(i)
    if (!voice?.active || !context || !p.dry) return
    voice.active = false
    const at = Math.max(0, voice.at)
    if (!voice.playing) {
      p.audio.currentTime = at
      const now = context.currentTime
      voice.out.gain.setTargetAtTime(0, now, SCRATCH_XFADE_S / 3)
      p.dry.gain.setTargetAtTime(1, now, SCRATCH_XFADE_S / 3)
      update(i, { position: at }, false)
      return
    }
    // The record runs on at the deck's speed while the element goes a little further on, then
    // the element is heard again from there.
    voice.node.port.postMessage({ run: p.view.rate })
    p.audio.currentTime = at + SCRATCH_LEAD_S * p.view.rate
    setTimeout(() => {
      if (voice.active || !context || !p.dry) return
      const now = context.currentTime
      voice.out.gain.setTargetAtTime(0, now, SCRATCH_XFADE_S / 3)
      p.dry.gain.setTargetAtTime(1, now, SCRATCH_XFADE_S / 3)
    }, SCRATCH_LEAD_S * 1000)
  },
}

/** A stream of this browser as heard right now, read again while a mix moves it. */
export function useLive(i: number, on: boolean): Live {
  const [live, setLive] = useState<Live>(() => webPlayer.live(i))
  useEffect(() => {
    if (!on) return
    const read = () =>
      setLive((was) => {
        const now = webPlayer.live(i)
        return was.fading === now.fading &&
          was.bass === now.bass &&
          was.treble === now.treble
          ? was
          : now
      })
    read()
    const timer = setInterval(read, LIVE_MS)
    return () => clearInterval(timer)
  }, [i, on])
  return live
}

/** Where the crossfader is while this browser fades its streams by itself (null: it does not). */
export function useMixing(): number | null {
  const [at, setAt] = useState<number | null>(null)
  useEffect(() => {
    const timer = setInterval(() => setAt(webPlayer.mixing()), LIVE_MS)
    return () => clearInterval(timer)
  }, [])
  return at
}

/** A stream of this browser, followed. */
export function useStream(i: number): StreamView {
  return useSyncExternalStore(webPlayer.subscribe, () => webPlayer.stream(i))
}

/** Whether this browser is offered as a speaker now, whether a gesture is awaited to sound, and
 * whether another tab took the speaker. */
export function usePlayerLink(): {
  connected: boolean
  blocked: boolean
  replaced: boolean
} {
  const key = useSyncExternalStore(
    webPlayer.subscribe,
    () => `${connected ? 1 : 0}${blocked ? 1 : 0}${replaced ? 1 : 0}`
  )
  return {
    connected: key[0] === "1",
    blocked: key[1] === "1",
    replaced: key[2] === "1",
  }
}

/** The source of the browsers that play, on the server. */
export const PLAYER_SOURCE = "breezone.player"
