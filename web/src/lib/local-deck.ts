/**
 * A deck of the table of ambience played by this browser instead of speakers: its playlist, where
 * it is and its sound live here (the server does not know them). Each deck has its own player
 * whose gain follows the deck's volume, the crossfader and the main volume of the table, so that
 * both decks played here are mixed here. What is kept in the browser: which decks play here and
 * their playlist; a page opened again finds them paused, at the start of their title.
 */
import { useSyncExternalStore } from "react"
import { appUrl } from "@/lib/base"

export type LocalSong = { url: string; title: string }

export type LocalDeck = {
  /** The deck plays here. */
  on: boolean
  queue: LocalSong[]
  /** The title playing or paused, from 1; null when none. */
  track: number | null
  playing: boolean
  /** Seconds, while a title is loaded. */
  position: number | null
  duration: number | null
  /** The last title that could not be read. */
  error: string | null
  /** The speed of playing: 1 as recorded. */
  rate: number
  /** The pitch kept whatever the speed (else it follows, as a record). */
  keepPitch: boolean
  /** Bass and treble, -10 to 10 as on speakers. */
  bass: number
  treble: number
}

/** What a deck keeps in the browser. */
type Kept = Pick<
  LocalDeck,
  "on" | "queue" | "track" | "rate" | "keepPitch" | "bass" | "treble"
>

const OFF: LocalDeck = {
  on: false,
  queue: [],
  track: null,
  playing: false,
  position: null,
  duration: null,
  error: null,
  rate: 1,
  keepPitch: true,
  bass: 0,
  treble: 0,
}

/** The range of the speed: from a quarter to three times as recorded (beyond, some browsers mute). */
export const RATE_MIN = 0.25
export const RATE_MAX = 3

const KEY = "breezone.local-deck."

type Player = {
  audio: HTMLAudioElement
  gain: GainNode | null
  bass: BiquadFilterNode | null
  treble: BiquadFilterNode | null
  /** What it plays, heard after its level: the spectrum shown over the speakers. */
  analyser: AnalyserNode | null
  /** The gain wanted, kept until the audio graph exists. */
  level: number
  view: LocalDeck
}

let context: AudioContext | null = null
const players = new Map<number, Player>()
const listeners = new Set<() => void>()

function emit() {
  for (const l of listeners) l()
}

const NOTHING: Kept = {
  on: false,
  queue: [],
  track: null,
  rate: 1,
  keepPitch: true,
  bass: 0,
  treble: 0,
}

const within = (v: unknown, min: number, max: number, or: number) =>
  typeof v === "number" && Number.isFinite(v)
    ? Math.min(max, Math.max(min, v))
    : or

function stored(id: number): Kept {
  try {
    const raw = localStorage.getItem(KEY + id)
    if (!raw) return NOTHING
    const v = JSON.parse(raw) as Partial<LocalDeck>
    const queue = Array.isArray(v.queue)
      ? v.queue.filter(
          (s): s is LocalSong =>
            !!s && typeof s.url === "string" && typeof s.title === "string"
        )
      : []
    const track =
      typeof v.track === "number" && v.track >= 1 && v.track <= queue.length
        ? v.track
        : null
    return {
      on: v.on === true,
      queue,
      track,
      rate: within(v.rate, RATE_MIN, RATE_MAX, 1),
      keepPitch: v.keepPitch !== false,
      bass: within(v.bass, -10, 10, 0),
      treble: within(v.treble, -10, 10, 0),
    }
  } catch {
    return NOTHING
  }
}

function keep(id: number, v: LocalDeck) {
  try {
    const kept: Kept = {
      on: v.on,
      queue: v.queue,
      track: v.track,
      rate: v.rate,
      keepPitch: v.keepPitch,
      bass: v.bass,
      treble: v.treble,
    }
    if (JSON.stringify(kept) === JSON.stringify(NOTHING))
      localStorage.removeItem(KEY + id)
    else localStorage.setItem(KEY + id, JSON.stringify(kept))
  } catch {
    // Without storage the deck is only forgotten when the page closes.
  }
}

/** The address of a song for this page: a path of the server under the app's path. */
const source = (url: string) => (url.startsWith("/") ? appUrl(url) : url)

function player(id: number): Player {
  let p = players.get(id)
  if (p) return p
  const audio = new Audio()
  audio.preload = "auto"
  p = {
    audio,
    gain: null,
    bass: null,
    treble: null,
    analyser: null,
    level: 1,
    view: { ...OFF, ...stored(id) },
  }
  players.set(id, p)
  speed(p)
  const set = (patch: Partial<LocalDeck>) => update(id, patch, false)
  audio.addEventListener("play", () => set({ playing: true, error: null }))
  audio.addEventListener("pause", () => set({ playing: false }))
  audio.addEventListener("timeupdate", () =>
    set({ position: audio.currentTime })
  )
  audio.addEventListener("durationchange", () =>
    set({ duration: Number.isFinite(audio.duration) ? audio.duration : null })
  )
  audio.addEventListener("ended", () => {
    const v = players.get(id)?.view
    if (v?.track && v.track < v.queue.length) start(id, v.track + 1)
    else set({ playing: false })
  })
  audio.addEventListener("error", () => {
    const v = players.get(id)?.view
    const title = v?.track ? v.queue[v.track - 1]?.title : null
    set({ playing: false, error: title ?? "?" })
  })
  return p
}

function update(id: number, patch: Partial<LocalDeck>, store = true) {
  const p = player(id)
  p.view = { ...p.view, ...patch }
  if (store) keep(id, p.view)
  emit()
}

/** The speed and pitch of the player, as its deck wants. */
function speed(p: Player) {
  p.audio.defaultPlaybackRate = p.view.rate
  p.audio.playbackRate = p.view.rate
  p.audio.preservesPitch = p.view.keepPitch
}

/** A step of the tone knobs, in decibels. */
const DB = 1.2

function tone(p: Player) {
  if (p.bass) p.bass.gain.value = p.view.bass * DB
  if (p.treble) p.treble.gain.value = p.view.treble * DB
}

/** The audio graph, made at the first gesture (a browser starts no sound before one). */
function connect(p: Player) {
  if (p.gain) return
  const Ctx =
    window.AudioContext ??
    (window as unknown as { webkitAudioContext?: typeof AudioContext })
      .webkitAudioContext
  if (!Ctx) {
    p.audio.volume = Math.min(1, p.level)
    return
  }
  context ??= new Ctx()
  const node = context.createMediaElementSource(p.audio)
  p.bass = context.createBiquadFilter()
  p.bass.type = "lowshelf"
  p.bass.frequency.value = 200
  p.treble = context.createBiquadFilter()
  p.treble.type = "highshelf"
  p.treble.frequency.value = 3000
  tone(p)
  p.gain = context.createGain()
  p.gain.gain.value = p.level
  p.analyser = context.createAnalyser()
  p.analyser.fftSize = 512
  p.analyser.smoothingTimeConstant = 0.75
  // The gain alone sets the level from now on.
  p.audio.volume = 1
  node
    .connect(p.bass)
    .connect(p.treble)
    .connect(p.gain)
    .connect(p.analyser)
    .connect(context.destination)
}

function wake(p: Player) {
  connect(p)
  if (context?.state === "suspended") void context.resume()
}

/** Plays a title of the playlist (from 1) from its start. */
function start(id: number, track: number) {
  const p = player(id)
  const song = p.view.queue[track - 1]
  if (!song) return
  wake(p)
  p.audio.src = source(song.url)
  speed(p)
  update(id, { track, position: 0, duration: null, error: null })
  void p.audio.play().catch(() => update(id, { playing: false }, false))
}

/** The title chosen is loaded but not playing (a page opened again). */
function loaded(p: Player) {
  const song = p.view.track ? p.view.queue[p.view.track - 1] : null
  return !!song && p.audio.src !== "" && p.audio.src.endsWith(source(song.url))
}

export const localDecks = {
  subscribe(l: () => void) {
    listeners.add(l)
    return () => listeners.delete(l)
  },
  view(id: number | undefined): LocalDeck {
    return id === undefined ? OFF : player(id).view
  },
  isOn(id: number) {
    return player(id).view.on
  },
  /** Plays here, or no longer (the player stops; its playlist is kept for later). */
  setOn(id: number, on: boolean) {
    const p = player(id)
    if (!on) p.audio.pause()
    update(id, { on })
  },
  toggle(id: number) {
    const p = player(id)
    if (p.view.playing) {
      p.audio.pause()
      return
    }
    if (!p.view.queue.length) return
    if (!p.view.track) return start(id, 1)
    if (!loaded(p)) return start(id, p.view.track)
    wake(p)
    void p.audio.play().catch(() => update(id, { playing: false }, false))
  },
  pause(id: number) {
    player(id).audio.pause()
  },
  next(id: number) {
    const v = player(id).view
    if (v.track && v.track < v.queue.length) start(id, v.track + 1)
  },
  /** Back to the start of the title, or the one before when it just started. */
  previous(id: number) {
    const p = player(id)
    const v = p.view
    if (!v.track) return
    if ((v.position ?? 0) > 3 || v.track === 1) {
      p.audio.currentTime = 0
      return
    }
    start(id, v.track - 1)
  },
  seek(id: number, seconds: number) {
    const p = player(id)
    if (loaded(p)) p.audio.currentTime = Math.max(0, seconds)
  },
  playTrack(id: number, track: number) {
    start(id, track)
  },
  /** At the end of the playlist; played at once when the deck plays nothing. */
  add(id: number, songs: LocalSong[]) {
    const v = player(id).view
    const from = v.queue.length + 1
    update(id, { queue: [...v.queue, ...songs] })
    if (!v.playing && songs.length) start(id, from)
  },
  /** The playlist becomes these songs, played from the first. */
  playNow(id: number, songs: LocalSong[]) {
    update(id, { queue: songs, track: null })
    if (songs.length) start(id, 1)
  },
  /** At a place of the playlist (from 1); played at once when the deck plays nothing. */
  insert(id: number, songs: LocalSong[], at: number) {
    const v = player(id).view
    const place = Math.min(Math.max(1, at), v.queue.length + 1)
    const queue = [...v.queue]
    queue.splice(place - 1, 0, ...songs)
    const track = v.track && v.track >= place ? v.track + songs.length : v.track
    update(id, { queue, track })
    if (!v.playing && songs.length) start(id, place)
  },
  remove(id: number, track: number) {
    const p = player(id)
    const v = p.view
    const queue = v.queue.filter((_, i) => i !== track - 1)
    if (v.track === track) {
      p.audio.pause()
      p.audio.removeAttribute("src")
      update(id, { queue, track: null, position: null, duration: null })
      return
    }
    update(id, {
      queue,
      track: v.track && v.track > track ? v.track - 1 : v.track,
    })
  },
  /** A title to another place (both from 1, the place counted once it is out of its own). */
  move(id: number, track: number, to: number) {
    const v = player(id).view
    const queue = [...v.queue]
    const [song] = queue.splice(track - 1, 1)
    if (!song) return
    queue.splice(to - 1, 0, song)
    let current = v.track
    if (current === track) current = to
    else if (current) {
      if (track < current && to >= current) current -= 1
      else if (track > current && to <= current) current += 1
    }
    update(id, { queue, track: current })
  },
  clear(id: number) {
    const p = player(id)
    p.audio.pause()
    p.audio.removeAttribute("src")
    update(id, { queue: [], track: null, position: null, duration: null })
  },
  /** The speed of playing (1 as recorded), and whether the pitch stays. */
  setSpeed(id: number, change: { rate?: number; keepPitch?: boolean }) {
    const p = player(id)
    update(id, {
      rate: within(change.rate, RATE_MIN, RATE_MAX, p.view.rate),
      keepPitch: change.keepPitch ?? p.view.keepPitch,
    })
    speed(p)
  },
  /** Bass and treble, -10 to 10 (heard once the audio graph exists, at the first gesture). */
  setTone(id: number, change: { bass?: number; treble?: number }) {
    const p = player(id)
    update(id, {
      bass: within(change.bass, -10, 10, p.view.bass),
      treble: within(change.treble, -10, 10, p.view.treble),
    })
    tone(p)
  },
  /** The share of the sound (0 to 1): the deck's volume × the crossfader × the main volume. */
  setLevel(id: number, level: number) {
    const p = player(id)
    p.level = Math.max(0, level)
    if (p.gain && context)
      p.gain.gain.setTargetAtTime(p.level, context.currentTime, 0.05)
    else if (!p.gain) p.audio.volume = Math.min(1, p.level)
  },
}

let bins: Uint8Array<ArrayBuffer> | null = null

/** The sound of the decks playing here, in `columns` bands from the bass to the treble (0 to 1,
 * the loudest deck in each); null when none plays here. */
export function localSpectrum(columns: number): number[] | null {
  const playing = [...players.values()].filter(
    (p) => p.view.on && p.view.playing && p.analyser
  )
  if (!playing.length) return null
  const out = new Array<number>(columns).fill(0)
  for (const p of playing) {
    const a = p.analyser!
    if (bins?.length !== a.frequencyBinCount)
      bins = new Uint8Array(a.frequencyBinCount)
    a.getByteFrequencyData(bins)
    // Bands spread as the ear hears, about 40 Hz to 16 kHz.
    const hz = a.context.sampleRate / a.fftSize
    const low = Math.max(1, 40 / hz)
    const high = Math.min(bins.length - 1, 16000 / hz)
    for (let i = 0; i < columns; i++) {
      const from = Math.floor(low * (high / low) ** (i / columns))
      const to = Math.max(
        from + 1,
        Math.floor(low * (high / low) ** ((i + 1) / columns))
      )
      let peak = 0
      for (let b = from; b < to; b++) peak = Math.max(peak, bins[b])
      out[i] = Math.max(out[i], peak / 255)
    }
  }
  return out
}

/** What a deck plays here, followed. */
export function useLocalDeck(id: number | undefined): LocalDeck {
  return useSyncExternalStore(localDecks.subscribe, () => localDecks.view(id))
}

/** A deck's share at this position of the crossfader (0: A, 1: B): full until the middle, then
 * down to nothing at the other end, as the table does for its speakers. */
export function deckShare(deck: 0 | 1, crossfader: number) {
  const x = Math.min(100, Math.max(0, crossfader))
  return Math.min(1, (deck === 0 ? 100 - x : x) / 50)
}

/** Which of these decks play here, followed. */
export function useLocalOn(ids: (number | undefined)[]): boolean[] {
  const key = useSyncExternalStore(localDecks.subscribe, () =>
    ids
      .map((id) => (id !== undefined && localDecks.isOn(id) ? "1" : "0"))
      .join("")
  )
  return [...key].map((c) => c === "1")
}
