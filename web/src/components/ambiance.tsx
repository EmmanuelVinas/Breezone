import {
  Fragment,
  useEffect,
  useId,
  useRef,
  useState,
  useSyncExternalStore,
  type DragEvent as ReactDragEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
  type RefObject,
} from "react"
import {
  useIsFetching,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query"
import {
  ChevronRight,
  Folder,
  GripVertical,
  Laptop,
  Lightbulb,
  ListMusic,
  MoreHorizontal,
  Pencil,
  Music,
  Radio,
  Pause,
  Play,
  RefreshCw,
  SkipBack,
  SkipForward,
  Speaker,
  Sun,
  Timer,
  Trash2,
  Upload,
  Volume2,
  Zap,
  Eye,
  EyeOff,
  Film,
  Undo2,
  X,
} from "lucide-react"
import { Link } from "react-router"
import { toast } from "sonner"
import type { Automation, AutomationInput, DeviceView } from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import { deviceType } from "@/lib/device-icons"
import { errorText } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { glow, type LightLook } from "@/lib/light-color"
import { deckLook, useLiveLight, type Lamp } from "@/lib/live-light"
import {
  isVideo,
  localPictures,
  localSpectrum,
  PLAYER_SOURCE,
  VIDEO_EXT,
  scratch,
  RATE_MAX,
  RATE_MIN,
  usePlayerLink,
  useLive,
  useMixing,
  useStream,
  webPlayer,
} from "@/lib/web-player"
import { cn } from "@/lib/utils"
import { LIGHT_COLORS, LIGHT_EFFECTS, LIGHT_SPEEDS } from "@/lib/ambiance-looks"
import { usePresenting } from "@/components/app-shell"
import { Confirm } from "@/components/confirm"
import {
  ScenarioBar,
  ScenarioList,
  scenariosOf,
  VideoBadge,
} from "@/components/ambiance-scenarios"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"

/* The page of the table of ambience: its speakers drawn as speakers, the lights as spots on the
 * sides of the page, the console (two decks, the table) and the music to load. */

type State = Record<string, unknown>
const stateOf = (d: DeviceView | undefined): State => (d?.state ?? {}) as State
const num = (v: unknown) => (typeof v === "number" ? v : null)
const words = (v: unknown) =>
  Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []
const text = (v: unknown) => (typeof v === "string" && v ? v : null)

/** What a speaker plays among the files dropped. */
const AUDIO_ACCEPT =
  ".mp3,.m4a,.aac,.flac,.wav,.ogg,.mp4,.m4v,.mov,.webm,audio/*,video/*"
const AUDIO_EXT = /\.(mp3|m4a|aac|flac|wav|ogg)$/i
const isAudio = (f: File) => AUDIO_EXT.test(f.name) || VIDEO_EXT.test(f.name)

/** What a line of the library carries when dragged on a wheel: a favourite, or songs of the folder. */
const FAVORITE_TYPE = "text/x-breezone-favorite"
const SONGS_TYPE = "text/x-breezone-songs"
/** A folder of the library dragged whole: its module and its path. */
const FOLDER_TYPE = "text/x-breezone-folder"
/** What a dragged folder brings at most: its songs, then those of its folders, so deep. */
const FOLDER_SONGS = 500
const FOLDER_DEPTH = 3
/** A title of a playlist dragged to another place of it: its deck and its number. */
const TRACK_TYPE = "text/x-breezone-track"
type Song = { url: string; title: string }

/** Songs at the end of a deck's playlist: played at once when the deck plays nothing. */
async function addSongs(d: DeviceView, songs: Song[]) {
  for (const song of songs) await api.act(d.id, "audio.deck", "queue_url", song)
}

/** Songs played now: the playlist of the deck becomes them. */
async function playSongs(d: DeviceView, songs: Song[]) {
  for (const [i, song] of songs.entries())
    await api.act(d.id, "audio.deck", i === 0 ? "play_url" : "queue_url", song)
}

/** Songs put in a deck's playlist from a place (1, 2…). */
async function insertSongs(d: DeviceView, songs: Song[], at: number) {
  for (const [i, song] of songs.entries())
    await api.act(d.id, "audio.deck", "insert_url", {
      ...song,
      position: at + i,
    })
}

/** This browser as a speaker of the home: its device, once the server has it. */
function useMyPlayer(): DeviceView | undefined {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  return devices.data?.find(
    (d) => d.source === PLAYER_SOURCE && d.reference === webPlayer.id
  )
}

/** The songs of a folder of the library, then those of its folders (in their order). */
async function folderSongs(module: string, path: string, depth = 0) {
  const songs: Song[] = []
  const folder = await api.mediaFolder(module, path)
  songs.push(...folder.tracks.map((s) => ({ url: s.url, title: s.title })))
  if (depth < FOLDER_DEPTH)
    for (const f of folder.folders) {
      if (songs.length >= FOLDER_SONGS) break
      const inner = path ? `${path}/${f}` : f
      songs.push(...(await folderSongs(module, inner, depth + 1)))
    }
  return songs.slice(0, FOLDER_SONGS)
}

/** Whether a drag brings songs: some of the library, or a folder of it. */
const bringsSongs = (types: readonly string[]) =>
  types.includes(SONGS_TYPE) || types.includes(FOLDER_TYPE)

/** The songs dropped: read at once (the drop's data is gone after), a folder's then fetched. */
function songsOf(e: ReactDragEvent): Promise<Song[]> {
  try {
    const folder = e.dataTransfer.getData(FOLDER_TYPE)
    if (folder) {
      const { module, path } = JSON.parse(folder) as {
        module: string
        path: string
      }
      return folderSongs(module, path)
    }
    const songs: unknown = JSON.parse(
      e.dataTransfer.getData(SONGS_TYPE) || "[]"
    )
    return Promise.resolve(Array.isArray(songs) ? (songs as Song[]) : [])
  } catch {
    return Promise.resolve([])
  }
}

/** The files dropped from the computer, those of the folders dropped too (read at once: the
 * drop's items are gone after). */
function filesOf(e: ReactDragEvent): Promise<File[]> {
  const entries = [...e.dataTransfer.items]
    .map((i) => (i.kind === "file" ? i.webkitGetAsEntry?.() : null))
    .filter((x): x is FileSystemEntry => !!x)
  if (!entries.some((x) => x.isDirectory))
    return Promise.resolve([...e.dataTransfer.files])
  const read = async (entry: FileSystemEntry): Promise<File[]> => {
    if (entry.isFile)
      return [
        await new Promise<File>((ok, ko) =>
          (entry as FileSystemFileEntry).file(ok, ko)
        ),
      ]
    const reader = (entry as FileSystemDirectoryEntry).createReader()
    const inner: FileSystemEntry[] = []
    // A directory is read by batches, until one comes back empty.
    for (;;) {
      const batch = await new Promise<FileSystemEntry[]>((ok, ko) =>
        reader.readEntries(ok, ko)
      )
      if (!batch.length) break
      inner.push(...batch)
    }
    inner.sort((a, b) =>
      a.name.localeCompare(b.name, undefined, { numeric: true })
    )
    return (await Promise.all(inner.map(read))).flat()
  }
  return Promise.all(entries.map(read)).then((all) => all.flat())
}

/** The colour of each deck, as in the mockups. */
const DECK_COLOR = ["var(--color-primary)", "var(--color-warning)"] as const

/** Seconds as « 1:42 ». */
function clock(seconds: number) {
  const s = Math.max(0, Math.round(seconds))
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`
}

/** Drives a device: the devices are read again after, an error is told. */
export function useAct() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (p: {
      d: DeviceView
      trait: string
      action: string
      params: Record<string, unknown>
    }) => api.act(p.d.id, p.trait, p.action, p.params),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
}

/** The devices of the table: its decks, its table, its pads. */
export function useTable(module: string) {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const of = (reference: string) =>
    devices.data?.find((d) => d.source === module && d.reference === reference)
  return { devices, of }
}

/** A dragging gesture on an element: the pointer's moves until it is let go. */
function drag(
  e: ReactPointerEvent<HTMLElement>,
  move: (ev: PointerEvent) => void,
  end?: () => void
) {
  const el = e.currentTarget
  el.setPointerCapture(e.pointerId)
  move(e.nativeEvent)
  const onMove = (ev: PointerEvent) => move(ev)
  const onUp = () => {
    el.removeEventListener("pointermove", onMove)
    el.removeEventListener("pointerup", onUp)
    el.removeEventListener("pointercancel", onUp)
    end?.()
  }
  el.addEventListener("pointermove", onMove)
  el.addEventListener("pointerup", onUp)
  el.addEventListener("pointercancel", onUp)
}

/** How often a slider moved sends where it is (ms), and how long it keeps showing where it was
 * left before the server tells it (ms). */
const LIVE_SEND_MS = 150
const LIVE_HOLD_MS = 1500

/** A slider heard while it moves: where it is shown (the hand's place first, until the server
 * tells it), and how to move it, sent a few times a second rather than once let go. */
function useLiveSlider(
  value: number,
  onCommit: (v: number) => void
): [number, (v: number) => void] {
  const [draft, setDraft] = useState<number | null>(null)
  const commit = useRef(onCommit)
  const sent = useRef<{ v: number; at: number }>({ v: value, at: 0 })
  const pending = useRef<number | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const hold = useRef<ReturnType<typeof setTimeout> | null>(null)
  useEffect(() => {
    commit.current = onCommit
  })
  useEffect(() => {
    if (draft !== null && value === draft && pending.current === null)
      setDraft(null)
  }, [value, draft])
  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current)
      if (hold.current) clearTimeout(hold.current)
    },
    []
  )
  const flush = () => {
    timer.current = null
    const v = pending.current
    pending.current = null
    if (v === null || v === sent.current.v) return
    sent.current = { v, at: Date.now() }
    commit.current(v)
  }
  const move = (v: number) => {
    setDraft(v)
    pending.current = v
    const wait = LIVE_SEND_MS - (Date.now() - sent.current.at)
    if (wait <= 0) flush()
    else timer.current ??= setTimeout(flush, wait)
    if (hold.current) clearTimeout(hold.current)
    hold.current = setTimeout(() => setDraft(null), LIVE_HOLD_MS)
  }
  return [draft ?? value, move]
}

// ---------------------------------------------------------------------------------------------
// Speakers
// ---------------------------------------------------------------------------------------------

/** A soundbar (Beam, Arc, Ray…) is drawn as a bar, any other speaker as a bookshelf one. */
const isBar = (model: string | null) =>
  !!model && /beam|arc|ray|playbar|playbase|bar/i.test(model)

function SpeakerDefs({ id }: { id: string }) {
  return (
    <defs>
      <linearGradient id={`${id}-body`} x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stopColor="oklch(0.3 0.012 262)" />
        <stop offset=".55" stopColor="oklch(0.19 0.012 262)" />
        <stop offset="1" stopColor="oklch(0.14 0.012 262)" />
      </linearGradient>
      <radialGradient id={`${id}-cone`} cx=".42" cy=".38" r=".75">
        <stop offset="0" stopColor="oklch(0.36 0.01 262)" />
        <stop offset=".7" stopColor="oklch(0.17 0.01 262)" />
        <stop offset="1" stopColor="oklch(0.11 0.01 262)" />
      </radialGradient>
      <radialGradient id={`${id}-dome`} cx=".35" cy=".3" r=".8">
        <stop offset="0" stopColor="oklch(0.6 0.01 262)" />
        <stop offset=".5" stopColor="oklch(0.25 0.01 262)" />
        <stop offset="1" stopColor="oklch(0.12 0.01 262)" />
      </radialGradient>
    </defs>
  )
}

/** A speaker drawn as one: a cabinet, a tweeter, a woofer that beats while it plays. */
export function SpeakerDrawing({
  model,
  playing,
  color,
}: {
  model: string | null
  playing: boolean
  color: string | null
}) {
  const id = useId().replace(/:/g, "")
  const ring = playing && color ? color : "transparent"
  const cone = cn(
    "origin-center [transform-box:fill-box]",
    playing && "animate-[fz-thump_.46s_ease-in-out_infinite_alternate]"
  )
  if (isBar(model))
    return (
      <svg
        viewBox="0 0 268 86"
        className="w-56 drop-shadow-[0_14px_14px_#000c]"
        aria-hidden="true"
      >
        <SpeakerDefs id={id} />
        <path d="M8 66 L260 66 L250 80 L18 80 Z" fill="oklch(0.11 0.012 262)" />
        <rect
          x="4"
          y="12"
          width="260"
          height="56"
          rx="26"
          fill={`url(#${id}-body)`}
          stroke="oklch(1 0 0 / 8%)"
        />
        <rect
          x="2"
          y="10"
          width="264"
          height="60"
          rx="28"
          fill="none"
          stroke={ring}
          strokeWidth="2"
        />
        {[58, 130, 202].map((x) => (
          <g key={x} className={cone}>
            <circle cx={x} cy="40" r="15" fill="oklch(0.09 0.01 262)" />
            <circle cx={x} cy="40" r="12" fill={`url(#${id}-cone)`} />
            <circle cx={x} cy="40" r="5" fill={`url(#${id}-dome)`} />
          </g>
        ))}
        <circle cx="134" cy="19" r="2" fill={color ?? "oklch(0.5 0.02 260)"} />
      </svg>
    )
  return (
    <svg
      viewBox="0 0 124 176"
      className="w-24 drop-shadow-[0_14px_14px_#000c]"
      aria-hidden="true"
    >
      <SpeakerDefs id={id} />
      <path
        d="M100 10 L120 18 L120 170 L100 166 Z"
        fill="oklch(0.11 0.012 262)"
      />
      <rect
        x="4"
        y="8"
        width="98"
        height="160"
        rx="10"
        fill={`url(#${id}-body)`}
        stroke="oklch(1 0 0 / 8%)"
      />
      <circle cx="53" cy="44" r="19" fill="oklch(0.1 0.01 262)" />
      <circle cx="53" cy="44" r="13" fill={`url(#${id}-cone)`} />
      <circle cx="53" cy="44" r="6" fill={`url(#${id}-dome)`} />
      <circle
        cx="53"
        cy="110"
        r="41"
        fill="none"
        stroke={ring}
        strokeWidth="2"
      />
      <circle cx="53" cy="110" r="38" fill="oklch(0.09 0.01 262)" />
      <g className={cone}>
        <circle cx="53" cy="110" r="33" fill={`url(#${id}-cone)`} />
        <circle cx="53" cy="110" r="11" fill={`url(#${id}-dome)`} />
      </g>
      <rect
        x="30"
        y="156"
        width="46"
        height="2.5"
        rx="1"
        fill="oklch(1 0 0 / 22%)"
      />
    </svg>
  )
}

function DeckTag({ deck }: { deck: 0 | 1 | null }) {
  if (deck === null)
    return (
      <span className="rounded-md bg-muted px-1.5 py-0.5 text-[10px] font-bold text-muted-foreground">
        {t("Libre")}
      </span>
    )
  return (
    <span
      className={cn(
        "rounded-md px-1.5 py-0.5 text-[10px] font-bold",
        deck === 0 ? "bg-primary/15 text-primary" : "bg-warning/15 text-warning"
      )}
    >
      {deck === 0 ? "A" : "B"}
    </span>
  )
}

/** Columns of coloured cells and their reflection behind the speakers, moving while the table
 * plays (higher as the volume rises), dying down when it stops. Sonos does not give the sound itself:
 * for speakers, an animation; for the decks played in this browser, the spectrum of what plays. */
function Equalizer({ level }: { level: number }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const target = useRef(level)
  useEffect(() => {
    target.current = level
  }, [level])
  useEffect(() => {
    const c = canvas.current
    if (!c) return
    const g = c.getContext("2d")
    if (!g) return
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches
    const columns = 28
    const heights = new Array<number>(columns).fill(0)
    let shown = 0
    let frame = 0
    let t = 0
    const draw = () => {
      const r = c.getBoundingClientRect()
      const dpr = window.devicePixelRatio || 1
      if (c.width !== Math.round(r.width * dpr))
        c.width = Math.round(r.width * dpr)
      if (c.height !== Math.round(r.height * dpr))
        c.height = Math.round(r.height * dpr)
      const w = c.width
      const h = c.height
      g.clearRect(0, 0, w, h)
      const live = localSpectrum(columns)
      shown += ((live ? 1 : target.current) - shown) * 0.04
      t += still ? 0 : 0.016
      if (shown > 0.01) {
        const cw = w / columns
        const base = h * 0.72
        const cell = h * 0.035
        for (let i = 0; i < columns; i++) {
          const wave = live
            ? live[i]
            : 0.25 +
              0.55 *
                Math.abs(
                  Math.sin(t * 1.7 + i * 0.55) * Math.cos(t * 0.9 + i * 0.23)
                ) +
              (still ? 0 : 0.2 * Math.random())
          heights[i] += (wave * shown - heights[i]) * 0.25
          const cells = Math.round(heights[i] * 14)
          const hue = 280 - i * (300 / columns)
          for (let k = 0; k < cells; k++) {
            g.fillStyle = `hsla(${hue}, 85%, ${55 + k * 1.2}%, ${0.55 * Math.min(1, shown * 1.5)})`
            g.fillRect(
              i * cw + cw * 0.12,
              base - (k + 1) * (cell + 2),
              cw * 0.76,
              cell
            )
          }
          for (let k = 0; k < Math.min(cells, 6); k++) {
            g.fillStyle = `hsla(${hue}, 85%, 55%, ${(0.14 - k * 0.022) * Math.min(1, shown * 1.5)})`
            g.fillRect(
              i * cw + cw * 0.12,
              base + 4 + k * (cell + 2),
              cw * 0.76,
              cell
            )
          }
        }
      }
      frame = requestAnimationFrame(draw)
    }
    frame = requestAnimationFrame(draw)
    return () => cancelAnimationFrame(frame)
  }, [])
  return (
    <canvas
      ref={canvas}
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 size-full"
    />
  )
}

/** The part of a video's picture that is no black bar (fractions of it), found on a small copy. */
type Crop = { x: number; y: number; w: number; h: number }
const FULL: Crop = { x: 0, y: 0, w: 1, h: 1 }

function cropOf(v: HTMLVideoElement, probe: CanvasRenderingContext2D): Crop {
  const [w, h] = [64, 36]
  probe.drawImage(v, 0, 0, w, h)
  let data: Uint8ClampedArray
  try {
    data = probe.getImageData(0, 0, w, h).data
  } catch {
    return FULL
  }
  const lit = (x: number, y: number) => {
    const k = (y * w + x) * 4
    return Math.max(data[k], data[k + 1], data[k + 2]) > 24
  }
  const row = (y: number) => [...Array(w).keys()].some((x) => lit(x, y))
  const col = (x: number) => [...Array(h).keys()].some((y) => lit(x, y))
  let [top, bottom, left, right] = [0, h - 1, 0, w - 1]
  while (top < bottom && !row(top)) top++
  while (bottom > top && !row(bottom)) bottom--
  while (left < right && !col(left)) left++
  while (right > left && !col(right)) right--
  // A dark scene is no black bar: keep the picture whole.
  if (bottom - top < h / 3 || right - left < w / 3) return FULL
  // One pixel more off a bar: its edge is often blurred.
  const [x0, x1] = [left ? left + 1 : 0, right < w - 1 ? right : w]
  const [y0, y1] = [top ? top + 1 : 0, bottom < h - 1 ? bottom : h]
  return { x: x0 / w, y: y0 / h, w: (x1 - x0) / w, h: (y1 - y0) / h }
}

/** How much of each side of the picture fades into the page: its corners round and soft. */
const FEATHER = 0.16

/** Fades the four edges of what is drawn in a rectangle. */
function feather(
  g: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number
) {
  g.globalCompositeOperation = "destination-in"
  for (const [x1, y1] of [
    [x + w, y],
    [x, y + h],
  ]) {
    const edge = g.createLinearGradient(x, y, x1, y1)
    edge.addColorStop(0, "transparent")
    edge.addColorStop(FEATHER, "#000")
    edge.addColorStop(1 - FEATHER, "#000")
    edge.addColorStop(1, "transparent")
    g.fillStyle = edge
    g.fillRect(x, y, w, h)
  }
  g.globalCompositeOperation = "source-over"
}

/** The picture of the videos played in this browser, behind the spectrum: the one heard most, the
 * other fading in as the mix goes to it. Black bars of the file are cut away. Tells the stream
 * shown (null when none). */
function VideoLayer({
  hidden,
  onShown,
}: {
  hidden: boolean
  onShown: (stream: number | null) => void
}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const told = useRef(onShown)
  useEffect(() => {
    told.current = onShown
  }, [onShown])
  useEffect(() => {
    const c = canvas.current
    const g = c?.getContext("2d")
    const probe = document
      .createElement("canvas")
      .getContext("2d", { willReadFrequently: true })
    if (!c || !g || !probe) return
    probe.canvas.width = 64
    probe.canvas.height = 36
    // Each picture is faded on its own, then laid on the stage.
    const layer = document.createElement("canvas").getContext("2d")
    if (!layer) return
    const crops = new WeakMap<HTMLVideoElement, { crop: Crop; at: number }>()
    let shown: number | null = null
    let frame = 0
    const draw = () => {
      frame = requestAnimationFrame(draw)
      const pictures = localPictures()
      const now = pictures[0]?.stream ?? null
      if (now !== shown) {
        shown = now
        told.current(now)
      }
      const r = c.getBoundingClientRect()
      const dpr = window.devicePixelRatio || 1
      const [w, h] = [Math.round(r.width * dpr), Math.round(r.height * dpr)]
      if (c.width !== w) c.width = w
      if (c.height !== h) c.height = h
      g.clearRect(0, 0, w, h)
      if (hidden) return
      pictures.forEach((p) => {
        const v = p.element
        const t0 = performance.now()
        let known = crops.get(v)
        if (!known || t0 - known.at > 1000) {
          known = { crop: cropOf(v, probe), at: t0 }
          crops.set(v, known)
        }
        const { crop } = known
        const [sw, sh] = [crop.w * v.videoWidth, crop.h * v.videoHeight]
        // Whole, as high as the stage (narrower than it, it fills its width), centred.
        const scale = Math.min(w / sw, h / sh)
        const [dw, dh] = [Math.round(sw * scale), Math.round(sh * scale)]
        if (layer.canvas.width !== dw) layer.canvas.width = dw
        if (layer.canvas.height !== dh) layer.canvas.height = dh
        layer.clearRect(0, 0, dw, dh)
        layer.drawImage(
          v,
          crop.x * v.videoWidth,
          crop.y * v.videoHeight,
          sw,
          sh,
          0,
          0,
          dw,
          dh
        )
        feather(layer, 0, 0, dw, dh)
        // Fades out with its sound as the mix goes to the other deck.
        g.globalAlpha = Math.min(1, p.share * 2)
        g.drawImage(layer.canvas, (w - dw) / 2, (h - dh) / 2)
      })
      g.globalAlpha = 1
    }
    frame = requestAnimationFrame(draw)
    return () => cancelAnimationFrame(frame)
  }, [hidden])
  return (
    <canvas
      ref={canvas}
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 size-full opacity-70"
    />
  )
}

const VIDEO_KEY = "breezone.ambiance.video"

/** In a presentation, how high the stage is for the console (decks and scenario) to end at the
 * bottom of the screen, the library below it: null otherwise. */
function useFillHeight(stage: RefObject<HTMLDivElement | null>) {
  const presenting = usePresenting()
  const [height, setHeight] = useState<number | null>(null)
  useEffect(() => {
    if (!presenting) return
    const measure = () => {
      const s = stage.current
      const console = document.querySelector("[data-ambiance-console]")
      if (!s || !console) return setHeight(null)
      const at = s.getBoundingClientRect()
      const below = console.getBoundingClientRect().bottom - at.bottom
      setHeight(
        Math.round(window.innerHeight - (at.top + window.scrollY) - below - 16)
      )
    }
    const first = requestAnimationFrame(measure)
    const seen = new ResizeObserver(measure)
    const console = document.querySelector("[data-ambiance-console]")
    if (console) seen.observe(console)
    window.addEventListener("resize", measure)
    return () => {
      cancelAnimationFrame(first)
      seen.disconnect()
      window.removeEventListener("resize", measure)
    }
  }, [presenting, stage])
  return presenting ? height : null
}

/** The source of the browsers that offer themselves as speakers. */
const BROWSER = "breezone.player"

/** What the video shown is (title, deck, where it is), and the button to hide its picture. */
function VideoChip({
  stream,
  hidden,
  onToggle,
}: {
  stream: number
  hidden: boolean
  onToggle: () => void
}) {
  const v = useStream(stream)
  const song = v.track ? v.queue[v.track - 1] : null
  return (
    <>
      <div className="absolute top-4 left-4 z-10 flex max-w-[60%] items-center gap-2 rounded-full border bg-background/70 px-3 py-1.5 text-xs font-medium backdrop-blur">
        <Film className="size-3.5 shrink-0" />
        <span className="truncate">
          {song?.title ?? ""} · {stream === 0 ? "A" : "B"}
        </span>
        {v.position !== null && (
          <span className="ml-1 shrink-0 text-muted-foreground tabular-nums">
            {clock(v.position)}
            {v.duration ? ` / ${clock(v.duration)}` : ""}
          </span>
        )}
      </div>
      <button
        type="button"
        onClick={onToggle}
        aria-pressed={!hidden}
        title={hidden ? t("Afficher la vidéo") : t("Masquer la vidéo")}
        className="absolute top-4 right-4 z-10 flex items-center gap-1.5 rounded-full border bg-background/70 px-3 py-1.5 text-xs font-medium backdrop-blur hover:bg-background"
      >
        {hidden ? (
          <EyeOff className="size-3.5" />
        ) : (
          <Eye className="size-3.5" />
        )}
        {t("Vidéo")}
      </button>
    </>
  )
}

/** The speakers of the home on a stage, each with the deck that plays on it. */
export function SpeakerStage({
  speakers: all,
  module,
}: {
  speakers: DeviceView[]
  module: string
}) {
  const { of } = useTable(module)
  const stage = useRef<HTMLDivElement>(null)
  const fill = useFillHeight(stage)
  const [video, setVideo] = useState<number | null>(null)
  const [hidden, setHidden] = useState(
    () => localStorage.getItem(VIDEO_KEY) === "off"
  )
  const toggle = () => {
    if (hidden) localStorage.removeItem(VIDEO_KEY)
    else localStorage.setItem(VIDEO_KEY, "off")
    setHidden(!hidden)
  }
  const zones = [of("deck_a"), of("deck_b")].map((d) =>
    words(stateOf(d).zone_speakers)
  )
  const deckOf = (name: string): 0 | 1 | null =>
    zones[0].includes(name) ? 0 : zones[1].includes(name) ? 1 : null
  // A browser gone (closed, or another browser of the same computer) is no speaker of the room;
  // still shown while a deck plays on it, to see why the deck is silent.
  const speakers = all.filter(
    (d) => d.available || d.source !== BROWSER || deckOf(d.name) !== null
  )
  if (!speakers.length)
    return (
      <p className="text-sm text-muted-foreground">{t("Aucune enceinte.")}</p>
    )
  // The loudest speaker playing the music of a deck sets how high the columns go (a speaker of no
  // deck, or the sound of a TV through it, is no music of the table).
  const level = Math.max(
    0,
    ...speakers
      .filter((d) => {
        const st = stateOf(d)
        return (
          d.available &&
          st.playing === true &&
          deckOf(d.name) !== null &&
          st.source !== "tv" &&
          st.source !== "line_in"
        )
      })
      .map((d) => 0.45 + 0.55 * ((num(stateOf(d).volume) ?? 50) / 100))
  )
  return (
    <div
      ref={stage}
      className="relative flex flex-wrap items-end justify-around gap-6 overflow-hidden rounded-3xl bg-[radial-gradient(ellipse_at_50%_100%,var(--color-muted),transparent_70%)] px-4 pt-6 pb-4"
      style={fill ? { minHeight: fill } : undefined}
    >
      <VideoLayer hidden={hidden} onShown={setVideo} />
      {video !== null && !hidden && (
        <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(to_top,var(--background)_0%,transparent_45%)]" />
      )}
      <Equalizer level={level} />
      {video !== null && (
        <VideoChip stream={video} hidden={hidden} onToggle={toggle} />
      )}
      {speakers.map((d) => {
        const s = stateOf(d)
        const deck = deckOf(d.name)
        const color = deck === null ? null : DECK_COLOR[deck]
        const volume = num(s.volume) ?? 0
        return (
          <div
            key={d.id}
            className="relative flex min-w-28 flex-col items-center gap-1"
          >
            <div className="flex h-44 items-end">
              <SpeakerDrawing
                model={text(s.model)}
                playing={d.available && s.playing === true}
                color={color}
              />
            </div>
            <div className="mt-1 flex items-center gap-1.5 text-sm font-medium">
              {d.name}
              <DeckTag deck={deck} />
            </div>
            <div className="text-xs text-muted-foreground">
              {d.available ? (text(s.model) ?? "") : t("Indisponible")}
            </div>
            <div className="relative mt-1 h-1 w-24 rounded-full bg-muted">
              <i
                className="absolute inset-y-0 left-0 rounded-full"
                style={{
                  width: `${volume}%`,
                  background: color ?? "var(--color-muted-foreground)",
                }}
              />
            </div>
          </div>
        )
      })}
    </div>
  )
}

// ---------------------------------------------------------------------------------------------
// Lights as spots
// ---------------------------------------------------------------------------------------------

function SpotDrawing({ lit, color }: { lit: boolean; color: string }) {
  return (
    <svg
      viewBox="0 0 60 44"
      className="w-14"
      aria-hidden="true"
      style={lit ? { filter: `drop-shadow(0 0 10px ${color})` } : undefined}
    >
      <rect
        x="2"
        y="16"
        width="12"
        height="12"
        rx="3"
        fill="oklch(0.22 0.02 262)"
      />
      <path
        d="M14 10 L44 4 Q52 3 52 12 L52 32 Q52 41 44 40 L14 34 Z"
        fill="oklch(0.25 0.012 262)"
        stroke="oklch(1 0 0 / 12%)"
      />
      <ellipse
        cx="51"
        cy="22"
        rx="4"
        ry="15"
        // A style, not the attribute: the colour may be a CSS variable.
        style={{ fill: lit ? color : "oklch(0.3 0.01 262)" }}
      />
    </svg>
  )
}

/** A light as a spot: lit, it throws its colour on the page; a click switches it, a drag on its name sets its brightness. */
function Spot({
  d,
  side,
  top,
  deck,
  stream,
  lamp,
}: {
  d: DeviceView
  side: "l" | "r"
  /** Where it stands on the side of the page (a CSS length). */
  top?: string
  /** The deck it follows (0: A, 1: B). */
  deck?: 0 | 1
  /** The deck streaming to its entertainment area: the spot moves as the lamp does. */
  stream?: DeviceView
  /** Its place among the lamps of that area (each takes its own colour). */
  lamp?: Lamp
}) {
  const act = useAct()
  const s = stateOf(d)
  const live = stream !== undefined
  const on = s.on === true && d.available
  // Streamed, the lamp's colour of the moment (`--lamp`, set as the frames go).
  const color = live ? `var(--lamp, ${deckLook(stream)})` : glow(s as LightLook)
  const { beam, root } = useLiveLight<HTMLElement>(stream, live, lamp)
  const [draft, setDraft] = useState<number | null>(null)
  const brightness = draft ?? num(s.brightness) ?? 100
  const usable = d.can_control && d.available
  const setBrightness = (e: ReactPointerEvent<HTMLElement>) => {
    if (!usable) return
    const y0 = e.clientY
    const b0 = brightness
    let v = b0
    drag(
      e,
      (ev) => {
        v = Math.round(Math.max(1, Math.min(100, b0 + (y0 - ev.clientY) / 2)))
        setDraft(v)
      },
      () => {
        act.mutate(
          { d, trait: "light", action: "set", params: { brightness: v } },
          { onSettled: () => setDraft(null) }
        )
      }
    )
  }
  const placed = top !== undefined
  return (
    <div
      ref={root}
      className={cn(
        "pointer-events-none w-24",
        placed && "absolute",
        placed && (side === "l" ? "left-1" : "right-1")
      )}
      style={placed ? { top } : undefined}
    >
      {placed && (
        <div
          aria-hidden="true"
          className={cn(
            "absolute top-5 h-[560px] w-[820px] mix-blend-screen blur-[26px]",
            !live && "transition-opacity duration-500"
          )}
          style={{
            marginTop: -280,
            opacity: live ? 1 : on ? (brightness / 100) * 0.5 : 0,
            [side === "l" ? "left" : "right"]: 50,
            transformOrigin: side === "l" ? "0 50%" : "100% 50%",
            transform: `rotate(${side === "l" ? 18 : -18}deg)`,
          }}
        >
          <i
            ref={beam}
            className="absolute inset-0"
            style={{
              background: `linear-gradient(${side === "l" ? 90 : 270}deg, ${color}, color-mix(in oklch, ${color} 45%, transparent) 40%, transparent 95%)`,
              clipPath:
                side === "l"
                  ? "polygon(0 47%,100% 2%,100% 98%,0 53%)"
                  : "polygon(100% 47%,0 2%,0 98%,100% 53%)",
            }}
          />
        </div>
      )}
      <button
        type="button"
        disabled={!usable || act.isPending}
        onClick={() =>
          act.mutate({ d, trait: "light", action: "set", params: { on: !on } })
        }
        className={cn(
          "pointer-events-auto block disabled:opacity-50",
          side === "r" && "ml-auto -scale-x-100"
        )}
        aria-label={
          on
            ? t("Éteindre « {name} »", { name: d.name })
            : t("Allumer « {name} »", { name: d.name })
        }
      >
        <SpotDrawing lit={on || live} color={color} />
      </button>
      <div
        onPointerDown={setBrightness}
        className={cn(
          "pointer-events-auto mt-1 cursor-ns-resize touch-none text-[11px] leading-tight text-muted-foreground select-none",
          side === "r" && "text-right"
        )}
        title={t("Glisser vers le haut ou le bas pour régler l'intensité")}
      >
        <b className="flex items-center gap-1 truncate font-semibold text-foreground">
          {side === "r" && deck !== undefined && <DeckTag deck={deck} />}
          <span className="truncate">{d.name}</span>
          {side === "l" && deck !== undefined && <DeckTag deck={deck} />}
        </b>
        {live ? <LiveBadge /> : on ? `${brightness} %` : t("éteinte")}
      </div>
    </div>
  )
}

/** The lights as spots on both sides of a wide page (a row of spots on a narrow one), and the scenes. */
export function LightSpots({ lights: all }: { lights: DeviceView[] }) {
  const presenting = usePresenting()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  // An entertainment area is no lamp: its lamps are the spots.
  const isArea = (d: DeviceView) => d.traits.includes("light.show@1")
  const lamps = all.filter((d) => !isArea(d))
  const areas = (devices.data ?? []).filter(isArea)
  // The area a lamp streams in, if one does.
  const areaOf = (d: DeviceView) =>
    areas.find(
      (a) =>
        a.source_id === d.source_id && words(stateOf(a).lights).includes(d.name)
    )
  // The deck each light follows (itself, or its area), from the decks of the table.
  const deckOf = (d: DeviceView): 0 | 1 | undefined => {
    const names = [d.name, areaOf(d)?.name].filter(Boolean)
    for (const x of devices.data ?? []) {
      if (!x.traits.some((tr) => tr.startsWith("audio.deck@"))) continue
      const mine = words(stateOf(x).deck_lights)
      if (!names.some((n) => mine.includes(n as string))) continue
      return x.reference === "deck_b" ? 1 : 0
    }
    return undefined
  }
  // The lights given to the decks; every light until one is.
  const given = lamps.filter((d) => deckOf(d) !== undefined)
  const lights = given.length ? given : lamps
  // The deck streaming to a lamp's area, while it does.
  const streamOf = (d: DeviceView) => {
    const area = areaOf(d)
    if (stateOf(area).streaming !== true) return undefined
    return (devices.data ?? []).find(
      (x) =>
        x.traits.some((tr) => tr.startsWith("audio.deck@")) &&
        words(stateOf(x).deck_lights).includes(area!.name)
    )
  }
  // Where a lamp sits in its area (the order the module streams them in).
  const lampOf = (d: DeviceView) => {
    const names = words(stateOf(areaOf(d)).lights)
    return {
      index: Math.max(0, names.indexOf(d.name)),
      count: names.length || 1,
    }
  }
  const scenes = useQuery({
    queryKey: ["scenes"],
    queryFn: api.scenes,
    staleTime: 60_000,
  })
  const activate = useMutation({
    mutationFn: (s: { source_id: number; id: string }) =>
      api.activateScene(s.source_id, s.id),
    onError: (e) => toast.error(errorText(e)),
  })
  if (!lights.length) return null
  // Closer together when the page is too short for them all.
  const rows = Math.ceil(lights.length / 2)
  const sides = lights.map((d, i) => ({
    d,
    side: (i % 2 === 0 ? "l" : "r") as "l" | "r",
    top: `calc(120px + ${Math.floor(i / 2)} * clamp(110px, (100% - 120px) / ${rows}, 330px))`,
  }))
  return (
    <>
      {/* Out into the margins of the page when the screen is wider than the page. */}
      <div className="pointer-events-none absolute inset-0 z-10 hidden overflow-hidden min-[2150px]:-inset-x-12 min-[2350px]:-inset-x-28 min-[2550px]:-inset-x-44 xl:block">
        {sides.map(({ d, side, top }) => (
          <Spot
            key={d.id}
            d={d}
            side={side}
            top={top}
            deck={deckOf(d)}
            stream={streamOf(d)}
            lamp={lampOf(d)}
          />
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-3 xl:justify-end">
        <div className="flex gap-3 overflow-x-auto xl:hidden">
          {lights.map((d) => (
            <Spot
              key={d.id}
              d={d}
              side="l"
              deck={deckOf(d)}
              stream={streamOf(d)}
              lamp={lampOf(d)}
            />
          ))}
        </div>
        {/* In full screen the page is the show: no scenes to pick. */}
        {!!scenes.data?.length && !presenting && (
          <div className="relative z-20 flex flex-wrap items-center gap-1.5">
            <span className="mr-1 text-[11px] font-semibold tracking-wider text-muted-foreground uppercase">
              {t("Lumières")}
            </span>
            {scenes.data.slice(0, 8).map((s) => (
              <button
                key={`${s.source_id}-${s.id}`}
                type="button"
                onClick={() => activate.mutate(s)}
                className="rounded-full border px-2.5 py-1 text-xs hover:bg-muted"
              >
                {s.name}
              </button>
            ))}
          </div>
        )}
      </div>
    </>
  )
}

// ---------------------------------------------------------------------------------------------
// Controls of the console
// ---------------------------------------------------------------------------------------------

/** A rotary knob: drag up or down; its value is sent when let go. `log`: its turn follows ratios
 * (as much turn from 50 to 100 as from 100 to 200, fine around the middle); `travel`: the pixels
 * of a whole turn; `reset`: the value a double click gives back. */
function Knob({
  label,
  value,
  min,
  max,
  unit = "",
  signed = false,
  log = false,
  travel = 120,
  reset,
  color,
  disabled,
  onCommit,
}: {
  label: string
  value: number
  min: number
  max: number
  unit?: string
  signed?: boolean
  log?: boolean
  travel?: number
  reset?: number
  color: string
  disabled?: boolean
  onCommit: (v: number) => void
}) {
  const [draft, setDraft] = useState<number | null>(null)
  const v = draft ?? value
  const turn = (x: number) =>
    log ? Math.log(x / min) / Math.log(max / min) : (x - min) / (max - min)
  const valueAt = (k: number) =>
    log ? min * (max / min) ** k : min + k * (max - min)
  const angle = turn(v) * 270 - 135
  const shown = `${signed && v > 0 ? "+" : ""}${String(v).replace("-", "−")}${unit}`
  return (
    <div className="flex flex-col items-center gap-1 text-[10px] tracking-wider text-muted-foreground uppercase">
      <span>{label}</span>
      <button
        type="button"
        disabled={disabled}
        aria-label={`${label} : ${shown}`}
        className="relative size-11 cursor-ns-resize touch-none rounded-full border-2 border-border bg-[radial-gradient(circle_at_40%_35%,oklch(0.32_0.03_262),oklch(0.2_0.02_262))] disabled:opacity-50"
        onDoubleClick={() => {
          if (!disabled && reset !== undefined && reset !== value)
            onCommit(reset)
        }}
        onPointerDown={(e) => {
          if (disabled) return
          const y0 = e.clientY
          const k0 = turn(value)
          let next = value
          drag(
            e,
            (ev) => {
              const k = Math.max(
                0,
                Math.min(1, k0 + (y0 - ev.clientY) / travel)
              )
              next = Math.max(min, Math.min(max, Math.round(valueAt(k))))
              setDraft(next)
            },
            () => {
              setDraft(null)
              if (next !== value) onCommit(next)
            }
          )
        }}
      >
        <i
          className="absolute top-1 left-[calc(50%-2px)] h-3 w-1 rounded-full"
          style={{
            background: color,
            transformOrigin: "2px 17px",
            transform: `rotate(${angle}deg)`,
          }}
        />
      </button>
      <b className="text-[11px] font-semibold text-foreground normal-case">
        {shown}
      </b>
    </div>
  )
}

/** A switch under its label, the size of a knob. */
function Switch({
  label,
  on,
  color,
  disabled,
  onChange,
}: {
  label: string
  on: boolean
  color: string
  disabled?: boolean
  onChange: (on: boolean) => void
}) {
  return (
    <div className="flex flex-col items-center gap-1 text-[10px] tracking-wider text-muted-foreground uppercase">
      <span>{label}</span>
      <button
        type="button"
        role="switch"
        aria-checked={on}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!on)}
        className="relative my-2.5 h-6 w-10 rounded-full border disabled:opacity-50"
        style={{ background: on ? color : "var(--color-muted)" }}
      >
        <i
          className={cn(
            "absolute top-0.5 size-4 rounded-full bg-background transition-all",
            on ? "left-5" : "left-0.5"
          )}
        />
      </button>
      <b className="text-[11px]">&nbsp;</b>
    </div>
  )
}

/** A vertical fader, with the bars of the volume it sets beside it. */
function Fader({
  value,
  color,
  disabled,
  bars = "left",
  label,
  onCommit,
}: {
  value: number
  color: string
  disabled?: boolean
  bars?: "left" | "right"
  label: string
  onCommit: (v: number) => void
}) {
  const [v, move] = useLiveSlider(value, onCommit)
  const lit = Math.round((v / 100) * 16)
  const meter = (
    <div className="flex flex-col-reverse gap-[3px]" aria-hidden="true">
      {Array.from({ length: 16 }, (_, k) => (
        <i
          key={k}
          className="h-[9px] w-[7px] rounded-[2px]"
          style={{
            background:
              k < lit
                ? k > 12
                  ? "var(--color-warning)"
                  : color
                : "var(--color-muted)",
          }}
        />
      ))}
    </div>
  )
  return (
    <div className="flex flex-col items-center gap-2">
      <div className="flex h-48 items-stretch gap-2">
        {bars === "left" && meter}
        <div
          role="slider"
          aria-label={label}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={v}
          tabIndex={0}
          className={cn(
            "relative w-11 cursor-ns-resize touch-none",
            disabled && "pointer-events-none opacity-50"
          )}
          onKeyDown={(e) => {
            if (e.key === "ArrowUp") move(Math.min(100, v + 5))
            if (e.key === "ArrowDown") move(Math.max(0, v - 5))
          }}
          onPointerDown={(e) => {
            const el = e.currentTarget
            drag(e, (ev) => {
              const r = el.getBoundingClientRect()
              move(
                Math.round(
                  Math.max(
                    0,
                    Math.min(100, (1 - (ev.clientY - r.top) / r.height) * 100)
                  )
                )
              )
            })
          }}
        >
          <i className="absolute inset-y-0 left-[calc(50%-3px)] w-1.5 rounded-full bg-muted" />
          <i
            className="absolute left-0.5 h-6 w-10 rounded-md bg-linear-to-b from-foreground to-foreground/75 shadow-[0_3px_8px_#000a]"
            style={{ top: `calc(${100 - v}% - ${((100 - v) / 100) * 24}px)` }}
          >
            <i
              className="absolute inset-x-1 top-[11px] h-0.5"
              style={{ background: color }}
            />
          </i>
        </div>
        {bars === "right" && meter}
      </div>
      <span className="text-[11px] text-muted-foreground tabular-nums">
        {v} %
      </span>
    </div>
  )
}

/** Pixels of wheel for one step of the crossfader (1 %). */
const WHEEL_PX = 4

/** The crossfader: A on the left, B on the right. */
function Crossfader({
  value,
  disabled,
  onCommit,
}: {
  value: number
  disabled?: boolean
  onCommit: (v: number) => void
}) {
  const [v, move] = useLiveSlider(value, onCommit)
  const wheel = useRef<HTMLDivElement>(null)
  // The wheel or two fingers on a trackpad move it too (towards B to the right or down); kept
  // from scrolling the page while over it.
  useEffect(() => {
    const el = wheel.current
    if (!el || disabled) return
    let rest = 0
    const onWheel = (e: WheelEvent) => {
      e.preventDefault()
      rest += Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY
      const steps = Math.trunc(rest / WHEEL_PX)
      if (!steps) return
      rest -= steps * WHEEL_PX
      move(Math.max(0, Math.min(100, v + steps)))
    }
    el.addEventListener("wheel", onWheel, { passive: false })
    return () => el.removeEventListener("wheel", onWheel)
  })
  return (
    <div>
      <div
        ref={wheel}
        role="slider"
        aria-label={t("Crossfader")}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={v}
        tabIndex={0}
        className={cn(
          "relative h-10 cursor-ew-resize touch-none",
          disabled && "pointer-events-none opacity-50"
        )}
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft") move(Math.max(0, v - 5))
          if (e.key === "ArrowRight") move(Math.min(100, v + 5))
        }}
        onPointerDown={(e) => {
          const el = e.currentTarget
          drag(e, (ev) => {
            const r = el.getBoundingClientRect()
            move(
              Math.round(
                Math.max(
                  0,
                  Math.min(100, ((ev.clientX - r.left) / r.width) * 100)
                )
              )
            )
          })
        }}
      >
        <i className="absolute inset-x-0 top-[calc(50%-4px)] h-2 rounded-full bg-linear-to-r from-primary/60 via-muted to-warning/60" />
        <i
          className="absolute top-0.5 h-9 w-7 -translate-x-1/2 rounded-lg bg-linear-to-r from-foreground to-foreground/75 shadow-[0_3px_8px_#000a]"
          style={{ left: `${v}%` }}
        >
          <i className="absolute inset-y-1.5 left-[13px] w-0.5 bg-background" />
        </i>
      </div>
      <div className="flex justify-between text-[11px] font-bold">
        <span className="text-primary">A</span>
        <span className="font-medium text-muted-foreground">
          {t("Crossfader")}
        </span>
        <span className="text-warning">B</span>
      </div>
    </div>
  )
}

/** Where a deck is in its track, moving on between two readings while it plays. */
function usePosition(position: number | null, playing: boolean) {
  const [seen, setSeen] = useState(position)
  const [ticks, setTicks] = useState(0)
  // A new reading: counted from it again.
  if (seen !== position) {
    setSeen(position)
    setTicks(0)
  }
  useEffect(() => {
    if (!playing) return
    const id = setInterval(() => setTicks((n) => n + 1), 500)
    return () => clearInterval(id)
  }, [playing])
  return position === null ? null : position + ticks / 2
}

/** A turn of the record under the hand, as a vinyl at 33 rpm (s of the track). */
const SCRATCH_TURN_S = 1.8
/** Seconds of the track for a pixel of wheel or trackpad over the record, and how long after the
 * last move the record is let go (ms). */
const SCRATCH_WHEEL_S = 0.004
const SCRATCH_IDLE_MS = 200

/** The wheel of a deck: it turns while the deck plays. Played by this browser, it is a record under
 * the hand: held and moved (or two fingers over it), the track is heard at the speed and in the
 * direction of the hand, and runs on from there once let go. Elsewhere, turned by hand, it moves
 * within the track (a turn is 20 s), and the speakers go there once it is let go. A favourite
 * dropped on it is loaded. */
function Jog({
  letter,
  color,
  playing,
  position,
  duration,
  stream,
  onSeek,
  onDrop,
  onSongs,
}: {
  letter: string
  color: string
  playing: boolean
  position: number | null
  duration: number | null
  /** The stream of this browser that plays the deck, when it does (it can be scratched). */
  stream: number | null
  onSeek: (to: number) => void
  onDrop: (favorite: string) => void
  onSongs: (songs: Song[]) => void
}) {
  const [turned, setTurned] = useState(0)
  const [shift, setShift] = useState<number | null>(null)
  const [held, setHeld] = useState(false)
  const [over, setOver] = useState(false)
  const center = useRef<[number, number]>([0, 0])
  const disc = useRef<HTMLDivElement>(null)
  // Two fingers on a trackpad, or the wheel, scratch the record too. Over the record they never
  // scroll the page, even when it cannot be scratched (yet: the title is still being decoded).
  useEffect(() => {
    const el = disc.current
    if (!el) return
    let moved: number | null = null
    let idle: ReturnType<typeof setTimeout> | null = null
    const onWheel = (e: WheelEvent) => {
      e.preventDefault()
      if (stream === null) return
      if (moved === null) {
        if (!scratch.begin(stream)) return
        moved = 0
        setHeld(true)
      }
      // Firefox may count a mouse wheel in lines, or pages: in pixels as a trackpad does.
      const px =
        e.deltaMode === WheelEvent.DOM_DELTA_LINE
          ? 16
          : e.deltaMode === WheelEvent.DOM_DELTA_PAGE
            ? 400
            : 1
      const d =
        (Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY) * px
      moved += d * SCRATCH_WHEEL_S
      scratch.move(stream, moved)
      setTurned((x) => x + ((d * SCRATCH_WHEEL_S) / SCRATCH_TURN_S) * 360)
      if (idle) clearTimeout(idle)
      idle = setTimeout(() => {
        moved = null
        setHeld(false)
        scratch.end(stream)
      }, SCRATCH_IDLE_MS)
    }
    el.addEventListener("wheel", onWheel, { passive: false })
    return () => {
      el.removeEventListener("wheel", onWheel)
      if (idle) clearTimeout(idle)
      if (moved !== null && stream !== null) scratch.end(stream)
    }
  }, [stream])
  const canSeek = position !== null && duration !== null
  const target =
    shift === null || position === null
      ? null
      : Math.max(0, Math.min(duration ?? 0, position + shift))
  return (
    <div
      ref={disc}
      onPointerEnter={() => stream !== null && scratch.prepare(stream)}
      className={cn(
        "relative aspect-square w-full max-w-60 shrink-0 cursor-grab touch-none rounded-full border-[3px] border-white/10 shadow-[0_0_0_6px_oklch(0.1_0.015_262),0_10px_30px_#0008] active:cursor-grabbing",
        over && "ring-4"
      )}
      style={{
        background:
          "radial-gradient(circle, oklch(0.17 0.02 262) 0 58%, transparent 58.5%), repeating-conic-gradient(oklch(1 0 0 / 14%) 0 1.2deg, transparent 1.2deg 6deg), radial-gradient(circle, oklch(0.24 0.025 262), oklch(0.14 0.018 262))",
        ...(over ? { ["--tw-ring-color" as string]: color } : {}),
      }}
      onDragOver={(e) => {
        const types = e.dataTransfer.types
        if (!types.includes(FAVORITE_TYPE) && !bringsSongs(types)) return
        e.preventDefault()
        setOver(true)
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault()
        setOver(false)
        const f = e.dataTransfer.getData(FAVORITE_TYPE)
        if (f) return onDrop(f)
        void songsOf(e)
          .then((songs) => songs.length && onSongs(songs))
          .catch((err) => toast.error(errorText(err)))
      }}
      onPointerDown={(e) => {
        const r = e.currentTarget.getBoundingClientRect()
        center.current = [r.left + r.width / 2, r.top + r.height / 2]
        const angle = (ev: PointerEvent) =>
          (Math.atan2(
            ev.clientY - center.current[1],
            ev.clientX - center.current[0]
          ) *
            180) /
          Math.PI
        let last = angle(e.nativeEvent)
        let total = 0
        if (stream !== null && scratch.begin(stream)) {
          setHeld(true)
          drag(
            e,
            (ev) => {
              const a = angle(ev)
              let da = a - last
              if (da > 180) da -= 360
              if (da < -180) da += 360
              last = a
              total += da
              setTurned((x) => x + da)
              scratch.move(stream, (total / 360) * SCRATCH_TURN_S)
            },
            () => {
              setHeld(false)
              scratch.end(stream)
            }
          )
          return
        }
        if (stream !== null) scratch.prepare(stream)
        setShift(0)
        drag(
          e,
          (ev) => {
            const a = angle(ev)
            let da = a - last
            if (da > 180) da -= 360
            if (da < -180) da += 360
            last = a
            total += da
            setTurned((x) => x + da)
            setShift((total / 360) * 20)
          },
          () => {
            const to =
              position === null
                ? null
                : Math.max(
                    0,
                    Math.min(duration ?? 0, position + (total / 360) * 20)
                  )
            setShift(null)
            if (canSeek && to !== null && Math.abs(total) >= 18)
              onSeek(Math.round(to))
          }
        )
      }}
    >
      {playing && (
        <i
          className="absolute -inset-2.5 rounded-full border-[3px] border-transparent"
          style={{ borderTopColor: color }}
        />
      )}
      <div
        className="absolute inset-0 rounded-full"
        style={{ transform: `rotate(${turned}deg)` }}
      >
        <div
          className={cn(
            "absolute inset-0 rounded-full",
            playing &&
              shift === null &&
              !held &&
              "animate-[spin_1.8s_linear_infinite]"
          )}
        >
          <i className="absolute inset-[16%] rounded-full bg-[repeating-radial-gradient(circle,oklch(0.16_0.02_262)_0_2px,oklch(0.19_0.022_262)_2px_4px)]" />
          <i
            className="absolute inset-[38%] grid place-items-center rounded-full text-lg font-extrabold text-primary-foreground not-italic"
            style={{ background: color }}
          >
            {letter}
          </i>
          <i className="absolute top-[9%] left-[calc(50%-2px)] h-[13%] w-1 rounded-full bg-foreground" />
        </div>
      </div>
      {shift !== null && (
        <span className="absolute top-0 left-1/2 -translate-x-1/2 -translate-y-full rounded-lg bg-foreground px-2 py-1 text-xs font-bold whitespace-nowrap text-background tabular-nums">
          {canSeek && target !== null
            ? `${shift >= 0 ? "+" : "−"}${Math.abs(Math.round(shift))} s → ${clock(target)}`
            : t("Pas de position sur ce que joue la platine")}
        </span>
      )}
    </div>
  )
}

/** The eight pads of a deck: buttons the automations listen to. */
/** The pads of a deck, lit from behind: in their colour once set, a night light of the deck's
 * colour while empty. */
/** The colours a pad may take (a pad without one takes that of its deck). */
const PAD_COLORS = [
  "#ff3b3b",
  "#ff8a1f",
  "#ffd21f",
  "#35d96b",
  "#22d3ee",
  "#3b82f6",
  "#a855f7",
  "#ec4899",
]

/** The automations that listen to a pad: a button trigger of its device, for it or any button. */
function listenersOf(
  list: Automation[] | undefined,
  pads: DeviceView,
  pad: number
) {
  return (list ?? []).filter((a) =>
    a.triggers.some(
      (tr) =>
        tr.kind === "button" &&
        tr.device_id === pads.id &&
        (tr.button == null || tr.button === pad)
    )
  )
}

/** What a pad starts, when the automation is one this page makes: that pad alone, one routine or
 * one scenario of the table, nothing else. */
type PadTarget =
  { kind: "routine"; id: number } | { kind: "scenario"; name: string }

function padTarget(
  a: Automation,
  pads: DeviceView,
  pad: number
): PadTarget | null {
  const [tr] = a.triggers
  const [step] = a.actions
  const plain =
    a.triggers.length === 1 &&
    tr.kind === "button" &&
    tr.device_id === pads.id &&
    tr.button === pad &&
    a.actions.length === 1 &&
    a.conditions.length === 0 &&
    a.else.length === 0 &&
    a.over.length === 0
  if (!plain) return null
  if (step.kind === "scene") return { kind: "routine", id: step.routine_id }
  if (
    step.kind === "device" &&
    step.trait === "audio.mixer" &&
    step.action === "run_scenario" &&
    typeof step.params.scenario === "string"
  )
    return { kind: "scenario", name: step.params.scenario }
  return null
}

const sameTarget = (a: PadTarget | null, b: PadTarget | null) =>
  JSON.stringify(a) === JSON.stringify(b)

/* The pads of a deck: a pad nothing listens to opens its sheet (name, colour, what it does); the
 * others are pressed, and the pencil turns them all into sheets. */
function Pads({
  d,
  deck,
  letter,
  color,
}: {
  d: DeviceView | undefined
  deck: DeviceView
  letter: string
  color: string
}) {
  const act = useAct()
  const admin = currentUser()?.role === "admin"
  const automations = useQuery({
    queryKey: ["automations"],
    queryFn: api.automations,
    enabled: admin,
  })
  const routines = useQuery({
    queryKey: ["routines"],
    queryFn: api.routines,
    enabled: admin,
  })
  const [editing, setEditing] = useState(false)
  const [sheet, setSheet] = useState<number | null>(null)
  // A long press opens the sheet; the click that ends it must not press the pad too.
  const hold = useRef<{ timer?: number; opened: boolean }>({ opened: false })
  if (!d) return null
  const s = stateOf(d)
  const labels = words(s.labels)
  const colors = words(s.colors)
  const count = Math.max(1, num(s.buttons) ?? 8)
  const settable = admin && deck.can_control && automations.isSuccess
  /** What pressing the pad does, for a pad without a name: its routine, its scenario, or the
   * automation that listens to it. */
  const doing = (pad: number) => {
    const listeners = listenersOf(automations.data, d, pad)
    for (const a of listeners) {
      const target = padTarget(a, d, pad)
      if (target?.kind === "scenario") return target.name
      if (target?.kind === "routine")
        return routines.data?.find((r) => r.id === target.id)?.name ?? null
    }
    return listeners[0]?.name ?? null
  }
  const release = () => {
    window.clearTimeout(hold.current.timer)
    hold.current.timer = undefined
  }
  const open = (pad: number) => {
    release()
    hold.current.opened = true
    setSheet(pad)
  }
  return (
    <div className="grid gap-1.5">
      {settable && (
        <div className="flex items-center justify-between px-1 text-[10px] font-bold tracking-widest text-muted-foreground">
          <span>{t("PADS")}</span>
          <button
            type="button"
            onClick={() => setEditing((e) => !e)}
            aria-pressed={editing}
            title={t("Régler les pads")}
            className={cn(
              "flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:text-foreground",
              editing && "text-foreground"
            )}
            style={editing ? { color } : undefined}
          >
            {editing ? (
              t("Terminé")
            ) : (
              <>
                <Pencil className="size-3" aria-hidden />
                {t("Régler")}
              </>
            )}
          </button>
        </div>
      )}
      <div className="grid grid-cols-4 gap-2 rounded-2xl bg-black/30 p-2 shadow-[inset_0_2px_6px_#000a] @xl:grid-cols-8">
        {Array.from({ length: count }, (_, i) => {
          const own = /^#[0-9a-f]{6}$/i.test(colors[i] ?? "") ? colors[i] : null
          const empty = !own && !labels[i]
          const unwired =
            settable && listenersOf(automations.data, d, i + 1).length === 0
          const what = settable && !unwired ? doing(i + 1) : null
          const name = labels[i] || what || t("Pad {n}", { n: i + 1 })
          return (
            <button
              key={i}
              type="button"
              disabled={!d.can_control || !d.available}
              title={
                settable
                  ? `${name} · ${t("clic droit ou appui long pour le régler")}`
                  : name
              }
              onPointerDown={() => {
                if (!settable) return
                release()
                hold.current.opened = false
                hold.current.timer = window.setTimeout(() => open(i + 1), 550)
              }}
              onPointerUp={release}
              onPointerLeave={release}
              onPointerCancel={release}
              onContextMenu={(e) => {
                if (!settable) return
                e.preventDefault()
                open(i + 1)
              }}
              onClick={() => {
                if (hold.current.opened) {
                  hold.current.opened = false
                  return
                }
                if (settable && (editing || unwired)) setSheet(i + 1)
                else
                  act.mutate({
                    d,
                    trait: "button",
                    action: "press",
                    params: { button: i + 1, press: "single" },
                  })
              }}
              data-empty={empty || undefined}
              className={cn(
                "fz-pad flex h-12 flex-col justify-between overflow-hidden rounded-xl p-1.5 text-left text-[10.5px] leading-tight font-bold select-none [-webkit-touch-callout:none] disabled:opacity-50",
                editing &&
                  "outline-1 outline-offset-2 outline-white/35 outline-dashed"
              )}
              style={{ ["--c" as string]: own ?? color }}
            >
              <span className="text-[11px] leading-none opacity-70">
                {editing ? (
                  <Pencil className="size-3" />
                ) : unwired ? (
                  "+"
                ) : labels[i] || what ? (
                  i + 1
                ) : (
                  ""
                )}
              </span>
              <span className="truncate">{name}</span>
            </button>
          )
        })}
      </div>
      {sheet !== null && (
        <PadSheet
          pads={d}
          deck={deck}
          pad={sheet}
          letter={letter}
          deckColor={color}
          label={labels[sheet - 1] ?? ""}
          color={
            /^#[0-9a-f]{6}$/i.test(colors[sheet - 1] ?? "")
              ? colors[sheet - 1]
              : ""
          }
          automations={automations.data ?? []}
          onClose={() => setSheet(null)}
        />
      )}
    </div>
  )
}

/** Takes a pad off an automation that listens to it: its triggers on that pad go, and the
 * automation with them when it had no other. */
async function detach(a: Automation, pads: DeviceView, pad: number) {
  const triggers = a.triggers.filter(
    (tr) =>
      !(
        tr.kind === "button" &&
        tr.device_id === pads.id &&
        (tr.button == null || tr.button === pad)
      )
  )
  if (triggers.length === 0) return api.deleteAutomation(a.id)
  const input: AutomationInput = {
    name: a.name,
    enabled: a.enabled,
    triggers,
    match: a.match,
    conditions: a.conditions,
    actions: a.actions,
    else: a.else,
    mode: a.mode,
    over: a.over,
  }
  await api.updateAutomation(a.id, input)
}

/** A pad's sheet: its name, its colour and what it does (a routine, or anything through an
 * automation that listens to it). */
function PadSheet({
  pads,
  deck,
  pad,
  letter,
  deckColor,
  label,
  color,
  automations,
  onClose,
}: {
  pads: DeviceView
  deck: DeviceView
  pad: number
  letter: string
  deckColor: string
  label: string
  color: string
  automations: Automation[]
  onClose: () => void
}) {
  const qc = useQueryClient()
  const routines = useQuery({ queryKey: ["routines"], queryFn: api.routines })
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  // The table of the same module: its scenarios.
  const table = devices.data?.find(
    (x) => x.source === pads.source && x.reference === "table"
  )
  const scenarios = scenariosOf(table) ?? []
  const listeners = listenersOf(automations, pads, pad)
  const mine = listeners.find((a) => padTarget(a, pads, pad) !== null)
  const others = listeners.filter((a) => a !== mine)
  const [name, setName] = useState(label)
  const [hue, setHue] = useState(color)
  const [target, setTarget] = useState<PadTarget | null>(
    mine ? padTarget(mine, pads, pad) : null
  )
  const [detached, setDetached] = useState<number[]>([])
  const save = useMutation({
    mutationFn: async (clear: boolean) => {
      await api.act(deck.id, "audio.deck", "set_pad", {
        pad,
        name: clear ? "" : name.trim(),
        color: clear ? "" : hue,
      })
      for (const a of others.filter((a) => clear || detached.includes(a.id)))
        await detach(a, pads, pad)
      const chosen = clear ? null : target
      if (chosen === null || (chosen.kind === "scenario" && !table)) {
        if (mine) await api.deleteAutomation(mine.id)
        return
      }
      const what =
        chosen.kind === "routine"
          ? (routines.data?.find((r) => r.id === chosen.id)?.name ?? "")
          : chosen.name
      const input: AutomationInput = {
        name: t("Pad {n} de la platine {letter} : {routine}", {
          n: pad,
          letter,
          routine: what,
        }),
        enabled: true,
        triggers: [
          { kind: "button", device_id: pads.id, button: pad, press: "single" },
        ],
        match: "all",
        conditions: [],
        actions: [
          chosen.kind === "routine"
            ? { kind: "scene", routine_id: chosen.id }
            : {
                kind: "device",
                device_id: table!.id,
                trait: "audio.mixer",
                action: "run_scenario",
                params: { scenario: chosen.name },
              },
        ],
        else: [],
        mode: "single",
        over: [],
      }
      if (mine) await api.updateAutomation(mine.id, input)
      else await api.createAutomation(input)
    },
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["automations"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      onClose()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <span
              className="rounded-md px-1.5 py-0.5 text-[11px] font-extrabold text-background"
              style={{ background: deckColor }}
            >
              {letter}
            </span>
            {label
              ? `${t("Pad {n}", { n: pad })} · ${label}`
              : t("Pad {n}", { n: pad })}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Un pad est un bouton : ce qu'il fait se règle ici, ou dans une automatisation qui l'écoute."
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label htmlFor="pad-name">{t("Nom")}</Label>
            <Input
              id="pad-name"
              value={name}
              maxLength={40}
              placeholder={t("Pad {n}", { n: pad })}
              onChange={(e) => setName(e.target.value)}
            />
          </div>
          <div className="grid gap-2">
            <Label>{t("Couleur")}</Label>
            <div className="flex flex-wrap gap-2">
              {["", ...PAD_COLORS].map((c) => (
                <button
                  key={c || "deck"}
                  type="button"
                  onClick={() => setHue(c)}
                  aria-pressed={hue === c}
                  aria-label={c ? c : t("Couleur de la platine")}
                  title={c ? undefined : t("Couleur de la platine")}
                  className={cn(
                    "size-7 rounded-full border border-white/15",
                    hue === c &&
                      "ring-2 ring-foreground ring-offset-2 ring-offset-background"
                  )}
                  style={{ background: c || deckColor, opacity: c ? 1 : 0.45 }}
                />
              ))}
            </div>
          </div>
          <div className="grid gap-2">
            <Label>
              {t("Quand on l'appuie : lancer une routine ou un scénario")}
            </Label>
            <div className="flex flex-wrap gap-1.5">
              <button
                type="button"
                onClick={() => setTarget(null)}
                aria-pressed={target === null}
                className={cn(
                  "rounded-full border px-3 py-1 text-sm",
                  target === null
                    ? "border-transparent bg-muted font-semibold"
                    : "text-muted-foreground"
                )}
              >
                {t("Aucune")}
              </button>
              {[
                ...(routines.data ?? []).map((r) => ({
                  key: `r${r.id}`,
                  label: r.name,
                  value: { kind: "routine", id: r.id } as PadTarget,
                  Icon: Timer,
                })),
                ...scenarios.map((x) => ({
                  key: `s${x.name}`,
                  label: x.name,
                  value: { kind: "scenario", name: x.name } as PadTarget,
                  Icon: ListMusic,
                })),
              ].map(({ key, label: l, value, Icon }) => {
                const on = sameTarget(target, value)
                return (
                  <button
                    key={key}
                    type="button"
                    onClick={() => setTarget(value)}
                    aria-pressed={on}
                    className={cn(
                      "flex items-center gap-1.5 rounded-full border px-3 py-1 text-sm",
                      on &&
                        "border-transparent bg-primary font-semibold text-primary-foreground"
                    )}
                  >
                    <Icon className="size-3.5" aria-hidden />
                    {l}
                  </button>
                )
              })}
              <Link
                to="/routines"
                className="rounded-full border border-dashed px-3 py-1 text-sm text-muted-foreground hover:text-foreground"
              >
                {t("+ Nouvelle routine")}
              </Link>
            </div>
          </div>
          <div className="grid gap-1 text-sm">
            {others.length > 0 && (
              <p className="text-muted-foreground">
                {t("Aussi déclenché par ce pad :")}{" "}
                {others.map((a, i) => {
                  const off = detached.includes(a.id)
                  return (
                    <span key={a.id} className="whitespace-nowrap">
                      {i > 0 && ", "}
                      <Link
                        className={cn("underline", off && "line-through")}
                        to={`/programmations?automation=${a.id}`}
                      >
                        {a.name}
                      </Link>
                      <button
                        type="button"
                        onClick={() =>
                          setDetached((l) =>
                            off ? l.filter((x) => x !== a.id) : [...l, a.id]
                          )
                        }
                        aria-pressed={off}
                        aria-label={
                          off
                            ? t("Garder « {name} » sur ce pad", {
                                name: a.name,
                              })
                            : t("Retirer « {name} » de ce pad", {
                                name: a.name,
                              })
                        }
                        title={off ? t("Garder") : t("Retirer de ce pad")}
                        className="ml-0.5 inline-flex size-4 items-center justify-center rounded align-middle hover:text-destructive"
                      >
                        {off ? (
                          <Undo2 className="size-3" />
                        ) : (
                          <X className="size-3" />
                        )}
                      </button>
                    </span>
                  )
                })}
              </p>
            )}
            <Link
              className="w-fit text-muted-foreground underline hover:text-foreground"
              to={`/programmations?pad=${pads.id}-${pad}`}
            >
              {t(
                "Autre chose : une automatisation « quand ce pad est appuyé »"
              )}
            </Link>
          </div>
        </div>
        <DialogFooter className="sm:justify-between">
          {label || color || mine || others.length > 0 ? (
            <Button
              variant="ghost"
              className="text-destructive"
              disabled={save.isPending}
              onClick={() => save.mutate(true)}
            >
              {t("Vider le pad")}
            </Button>
          ) : (
            <span />
          )}
          <div className="flex gap-2">
            <Button variant="ghost" onClick={onClose}>
              {t("Annuler")}
            </Button>
            <Button
              disabled={save.isPending}
              onClick={() => save.mutate(false)}
            >
              {t("Enregistrer")}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

/* The lights of a deck: in sync, those it takes follow what it plays, in its colour (or that of the
 * track playing), at its brightness. A light follows one deck at most. */
function DeckLights({
  d,
  color,
  usable,
  send,
}: {
  d: DeviceView
  color: string
  usable: boolean
  send: (action: string, params?: Record<string, unknown>) => void
}) {
  const s = stateOf(d)
  const all = words(s.lights)
  const mine = words(s.deck_lights)
  const sync = s.sync === true
  // The entertainment areas among the lights: they stream in real time.
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices }).data
  const areas = (devices ?? []).filter(
    (x) => x.traits.includes("light.show@1") && all.includes(x.name)
  )
  const areaNames = areas.map((a) => a.name)
  const chosen = areas.filter((a) => mine.includes(a.name))
  const inChosen = chosen.flatMap((a) => words(stateOf(a).lights))
  const lamps = all.filter(
    (name) => !areaNames.includes(name) && !inChosen.includes(name)
  )
  const offset = num(s.light_offset) ?? 0
  const [offsetDraft, setOffsetDraft] = useState<number | null>(null)
  const hue = text(s.light_color) ?? LIGHT_COLORS[0]
  const brightness = num(s.light_brightness) ?? 70
  const effect = text(s.light_effect) ?? "fixed"
  const speed = text(s.light_speed) ?? "medium"
  const [draft, setDraft] = useState<number | null>(null)
  return (
    <div className="grid gap-2 text-xs">
      <div className="flex items-center gap-2">
        <Lightbulb className="size-4 shrink-0" style={{ color }} />
        <span className="flex-1 font-semibold">{t("Synchro")}</span>
        <button
          type="button"
          role="switch"
          aria-checked={sync}
          aria-label={t("Synchro des lumières")}
          disabled={!usable}
          onClick={() => send("set_lights", { sync: !sync })}
          className="relative h-6 w-10 rounded-full border disabled:opacity-50"
          style={{ background: sync ? color : "var(--color-muted)" }}
        >
          <i
            className={cn(
              "absolute top-0.5 size-4 rounded-full bg-background transition-all",
              sync ? "left-5" : "left-0.5"
            )}
          />
        </button>
      </div>
      {areas.map((a) => (
        <AreaRow
          key={a.id}
          area={a}
          on={mine.includes(a.name)}
          color={color}
          usable={usable}
          onToggle={() => send("toggle_light", { light: a.name })}
        />
      ))}
      <div className="flex flex-wrap gap-1.5">
        {lamps.length ? (
          lamps.map((name) => {
            const on = mine.includes(name)
            return (
              <button
                key={name}
                type="button"
                disabled={!usable}
                onClick={() => send("toggle_light", { light: name })}
                title={on ? undefined : t("Un clic la donne à cette platine")}
                className="flex items-center gap-1 rounded-full border px-2.5 py-1 disabled:opacity-50"
                style={
                  on
                    ? {
                        background: color,
                        borderColor: "transparent",
                        color: "var(--color-primary-foreground)",
                        fontWeight: 600,
                      }
                    : undefined
                }
              >
                <Lightbulb className="size-3" /> {name}
              </button>
            )
          })
        ) : areas.length ? null : (
          <span className="text-muted-foreground">{t("Aucune lumière.")}</span>
        )}
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        {LIGHT_COLORS.map((c) => (
          <button
            key={c}
            type="button"
            disabled={!usable}
            onClick={() => send("set_lights", { color: c })}
            aria-pressed={hue === c}
            aria-label={c}
            className={cn(
              "size-5 rounded-full border border-white/15 disabled:opacity-50",
              hue === c &&
                "ring-2 ring-foreground ring-offset-1 ring-offset-background"
            )}
            style={{ background: c }}
          />
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        {LIGHT_EFFECTS.map(({ id, label, Icon }) => (
          <button
            key={id}
            type="button"
            disabled={!usable}
            onClick={() => send("set_lights", { effect: id })}
            aria-pressed={effect === id}
            aria-label={label}
            title={label}
            className="grid size-8 place-items-center rounded-lg border disabled:opacity-50"
            style={
              effect === id
                ? {
                    background: color,
                    borderColor: "transparent",
                    color: "var(--color-primary-foreground)",
                  }
                : undefined
            }
          >
            <Icon className="size-4" />
          </button>
        ))}
        {effect !== "fixed" && (
          <div
            className="ml-auto inline-flex rounded-lg border p-0.5"
            role="group"
            aria-label={t("Vitesse")}
          >
            {LIGHT_SPEEDS.map(({ id, label }) => (
              <button
                key={id}
                type="button"
                disabled={!usable}
                onClick={() => send("set_lights", { speed: id })}
                aria-pressed={speed === id}
                className={cn(
                  "rounded-md px-2 py-1 disabled:opacity-50",
                  speed === id
                    ? "bg-muted font-semibold"
                    : "text-muted-foreground"
                )}
              >
                {label}
              </button>
            ))}
          </div>
        )}
      </div>
      {effect === "beat" && (
        <p className="text-muted-foreground">
          {t(
            "Au rythme : seulement la musique que Breezone sert (albums, fichiers déposés) ; une radio ou un favori respire."
          )}
        </p>
      )}
      <label className="flex items-center gap-2 text-muted-foreground">
        <Sun className="size-3.5 shrink-0" aria-label={t("Intensité")} />
        <input
          type="range"
          min={1}
          max={100}
          value={draft ?? brightness}
          disabled={!usable}
          onChange={(e) => setDraft(Number(e.target.value))}
          onPointerUp={() => {
            if (draft !== null) send("set_lights", { brightness: draft })
            setDraft(null)
          }}
          onKeyUp={() => {
            if (draft !== null) send("set_lights", { brightness: draft })
            setDraft(null)
          }}
          className="flex-1"
          style={{ accentColor: color }}
        />
        <span className="w-9 text-right text-foreground tabular-nums">
          {draft ?? brightness} %
        </span>
      </label>
      {chosen.length > 0 && (
        <>
          <label className="flex items-center gap-2 text-muted-foreground">
            <Timer className="size-3.5 shrink-0" aria-label={t("Décalage")} />
            <input
              type="range"
              min={-500}
              max={500}
              step={10}
              value={offsetDraft ?? offset}
              disabled={!usable}
              onChange={(e) => setOffsetDraft(Number(e.target.value))}
              onPointerUp={() => {
                if (offsetDraft !== null)
                  send("set_lights", { offset_ms: offsetDraft })
                setOffsetDraft(null)
              }}
              onKeyUp={() => {
                if (offsetDraft !== null)
                  send("set_lights", { offset_ms: offsetDraft })
                setOffsetDraft(null)
              }}
              className="flex-1"
              style={{ accentColor: "var(--color-primary)" }}
            />
            <span className="w-12 text-right text-foreground tabular-nums">
              {seconds(offsetDraft ?? offset)}
            </span>
          </label>
          <p className="text-muted-foreground">
            {t(
              "Décalage : si les lumières arrivent avant le son, poussez vers la droite."
            )}
          </p>
        </>
      )}
    </div>
  )
}

/** A shift in milliseconds, as seconds with their sign: « +0,12 s ». */
function seconds(ms: number) {
  const v = (ms / 1000).toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
    signDisplay: "exceptZero",
  })
  return `${v} s`
}

/** An entertainment area of a deck's lights: it streams in real time, its lamps grouped in it. */
function AreaRow({
  area,
  on,
  color,
  usable,
  onToggle,
}: {
  area: DeviceView
  on: boolean
  color: string
  usable: boolean
  onToggle: () => void
}) {
  const a = stateOf(area)
  const lamps = words(a.lights)
  const linked = a.linked === true
  const streaming = a.streaming === true
  return (
    <div
      className={cn(
        "grid gap-1.5 rounded-xl border p-2",
        on && "border-warning/55 bg-warning/10"
      )}
    >
      <div className="flex items-center gap-2">
        <Zap className="size-3.5 shrink-0 text-warning" />
        <span className="flex-1 truncate font-semibold">{area.name}</span>
        {!linked ? (
          <Link
            to={`/settings?tab=modules&module=${area.source_id}`}
            className="font-semibold text-primary"
          >
            {t("Relier le pont pour le temps réel ›")}
          </Link>
        ) : on && streaming ? (
          <LiveBadge />
        ) : (
          <>
            {!on && (
              <span className="text-muted-foreground">
                {tn(
                  lamps.length,
                  "{n} lampe · temps réel",
                  "{n} lampes · temps réel"
                )}
              </span>
            )}
            <button
              type="button"
              role="switch"
              aria-checked={on}
              aria-label={t("Temps réel sur « {name} »", { name: area.name })}
              disabled={!usable}
              onClick={onToggle}
              className="relative h-5 w-8 rounded-full border disabled:opacity-50"
              style={{ background: on ? color : "var(--color-muted)" }}
            >
              <i
                className={cn(
                  "absolute top-0.5 size-3.5 rounded-full bg-background transition-all",
                  on ? "left-3.5" : "left-0.5"
                )}
              />
            </button>
          </>
        )}
      </div>
      {on && (
        <div className="flex flex-wrap items-center gap-1">
          {lamps.map((name) => (
            <span
              key={name}
              className="flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold"
              style={{
                background: color,
                color: "var(--color-primary-foreground)",
              }}
            >
              <Lightbulb className="size-3" /> {name}
            </span>
          ))}
          {streaming && (
            <button
              type="button"
              disabled={!usable}
              onClick={onToggle}
              className="ml-auto text-muted-foreground underline-offset-2 hover:underline disabled:opacity-50"
            >
              {t("Retirer")}
            </button>
          )}
        </div>
      )}
    </div>
  )
}

/** « TEMPS RÉEL », its dot beating while the stream runs. */
export function LiveBadge() {
  return (
    <span className="inline-flex items-center gap-1 text-[10px] font-extrabold tracking-wider text-warning">
      <i className="size-1.5 animate-ping rounded-full bg-warning [animation-duration:0.9s]" />
      {t("TEMPS RÉEL")}
    </span>
  )
}

/** The colour of a track's lights: a dot in the playlist (dashed: the deck's), a click to choose. */
function TrackColor({
  title,
  color,
  disabled,
  onPick,
}: {
  title: string
  color: string
  disabled?: boolean
  onPick: (color: string) => void
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          disabled={disabled}
          aria-label={t("Lumières de « {title} »", {
            title: title.replace(AUDIO_EXT, ""),
          })}
          title={color ? undefined : t("Couleur de la platine")}
          className={cn(
            "size-3.5 shrink-0 rounded-full disabled:opacity-50",
            !color && "border border-dashed border-muted-foreground"
          )}
          style={color ? { background: color } : undefined}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="p-2">
        <div className="mb-1.5 text-xs text-muted-foreground">
          {t("Lumières de ce titre")}
        </div>
        <div className="flex max-w-48 flex-wrap gap-1.5">
          {LIGHT_COLORS.map((c) => (
            <DropdownMenuItem
              key={c}
              onSelect={() => onPick(c)}
              aria-label={c}
              className="size-6 rounded-full p-0"
              style={{ background: c }}
            />
          ))}
        </div>
        <DropdownMenuItem
          onSelect={() => onPick("")}
          className="mt-1.5 text-xs"
        >
          {t("Couleur de la platine")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function SideButton({
  on,
  color,
  label,
  children,
  onClick,
}: {
  on: boolean
  color: string
  /** Its name, shown as a tooltip and read by screen readers: the button shows an icon. */
  label: string
  children: ReactNode
  onClick: () => void
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={label}
      aria-label={label}
      aria-pressed={on}
      className="flex h-11 flex-col items-center justify-center gap-1 rounded-xl border [&_svg]:size-4.5"
      style={on ? { borderColor: color, color } : undefined}
    >
      <i
        className="block h-[3px] w-5 rounded-full"
        style={{ background: on ? color : "var(--color-muted)" }}
      />
      {children}
    </button>
  )
}

/** Where the playlist of a deck shows: folded, beside the deck (room enough in width), over
 * the deck (the console in a row without that room), under the deck (the console in a column). */
type QueuePlace = "closed" | "side" | "over" | "under"

/** A deck: what it plays, its wheel, its transport, its sound or its speakers, its pads. */
function Deck({
  d,
  pads,
  index,
  speakers,
  onLibrary,
  queue: place,
  onQueue,
}: {
  d: DeviceView | undefined
  pads: DeviceView | undefined
  index: 0 | 1
  speakers: string[]
  onLibrary: () => void
  queue: QueuePlace
  /** Opens or folds the playlist (`true`: opens it). */
  onQueue: (open?: boolean) => void
}) {
  const act = useAct()
  const qc = useQueryClient()
  const [panel, setPanel] = useState<"sound" | "speakers" | "lights">("sound")
  const showQueue = place !== "closed"
  const [dropping, setDropping] = useState(false)
  const [sending, setSending] = useState<string | null>(null)
  /* Where a title dragged over the playlist goes: before the title of this index (the number of
   * titles: at the end). */
  const [dropAt, setDropAt] = useState<number | null>(null)
  const picker = useRef<HTMLInputElement>(null)
  const st = stateOf(d)
  const heard = usePosition(num(st.track_position), st.playing === true)
  /* This browser as a speaker: the deck plays here when it is among its speakers (on the stream
   * of the deck: A on the first, B on the second). */
  const me = useMyPlayer()
  const local = useStream(index)
  const link = usePlayerLink()
  const zoneNames = words(st.zone_speakers)
  const here = !!me && zoneNames.includes(me.name)
  const live = useLive(index, here && local.playing)
  useEffect(() => {
    if (here && local.error)
      toast.error(t("Lecture impossible : « {title} »", { title: local.error }))
  }, [here, local.error])
  if (!d) return null
  /* Songs dropped or picked: kept a day by Breezone, then played at once (the first, when the
   * deck plays nothing) or added to its queue. */
  const sendFiles = async (list: File[]) => {
    const files = list.filter(isAudio)
    if (!files.length) {
      toast.error(
        t("Fichiers audio seulement : MP3, M4A, AAC, FLAC, WAV ou OGG")
      )
      return
    }
    let first = !playing
    try {
      for (const f of files) {
        setSending(f.name)
        const media = await api.uploadMedia(f)
        await api.act(
          d.id,
          "audio.deck",
          first ? "play_url" : "queue_url",
          media
        )
        first = false
      }
      onQueue(true)
    } catch (e) {
      toast.error(errorText(e))
    } finally {
      setSending(null)
      qc.invalidateQueries({ queryKey: ["devices"] })
    }
  }
  const color = DECK_COLOR[index]
  const letter = index === 0 ? "A" : "B"
  const s = stateOf(d)
  /* Played here, what the player of this browser says is fresher than the server's reading. */
  const playing = here ? local.playing : s.playing === true
  const duration = here ? local.duration : num(s.track_duration)
  const position = here ? local.position : heard
  const zone = zoneNames
  const heardSomewhere = zone.length > 0
  /* Played here but not heard: the crossfader, the deck's volume or the main one is at nothing. */
  const silent =
    here && playing && !live.fading && (local.volume === 0 || local.muted)
  const usable = d.can_control && d.available
  const send = (action: string, params: Record<string, unknown> = {}) =>
    act.mutate({ d, trait: "audio.deck", action, params })
  const title =
    text(s.title)?.replace(AUDIO_EXT, "") ??
    text(s.station) ??
    (zone.length ? t("Rien en lecture") : t("Aucune enceinte"))
  const subtitle = [text(s.artist), text(s.title) ? text(s.station) : null]
    .filter(Boolean)
    .join(" · ")
  const side = (
    <div className="flex flex-col gap-2">
      <SideButton
        on={panel === "sound"}
        color={color}
        label={t("Son")}
        onClick={() => setPanel("sound")}
      >
        <Volume2 />
      </SideButton>
      <SideButton
        on={false}
        color={color}
        label={t("Musique")}
        onClick={onLibrary}
      >
        <Music />
      </SideButton>
      <SideButton
        on={panel === "speakers"}
        color={color}
        label={t("Enceintes")}
        onClick={() => setPanel("speakers")}
      >
        <Speaker />
      </SideButton>
      <SideButton
        on={showQueue}
        color={color}
        label={t("Playlist")}
        onClick={() => onQueue()}
      >
        <ListMusic />
      </SideButton>
      {s.sync !== undefined && (
        <SideButton
          on={panel === "lights"}
          color={color}
          label={t("Lumières")}
          onClick={() => setPanel("lights")}
        >
          <Lightbulb />
        </SideButton>
      )}
    </div>
  )
  const queue = words(s.queue)
  const videos = words(s.queue_kinds).map((k) => k === "video")
  const videoCount = videos.filter(Boolean).length
  const track = num(s.track)
  const queueHead = (
    <div className="mb-1.5 flex items-center gap-2 text-xs text-muted-foreground">
      <ListMusic className="size-4 shrink-0" style={{ color }} />
      <span className="flex-1 truncate">
        {tn(queue.length, "{n} titre", "{n} titres")}
        {videoCount > 0 && ` · ${tn(videoCount, "{n} vidéo", "{n} vidéos")}`}
      </span>
      {queue.length > 0 && (
        <Confirm
          title={t("Vider la playlist de la platine {letter} ?", { letter })}
          description={t(
            "Tous ses titres sont retirés, celui qui joue aussi. Les fichiers restent dans la bibliothèque."
          )}
          onConfirm={() => send("clear_queue")}
        >
          <button
            type="button"
            disabled={!usable}
            title={t("Vider la playlist")}
            aria-label={t("Vider la playlist")}
            className="grid size-8 shrink-0 place-items-center rounded-lg border text-foreground disabled:opacity-50"
          >
            <Trash2 className="size-4" />
          </button>
        </Confirm>
      )}
      <button
        type="button"
        disabled={!usable || !heardSomewhere || sending !== null}
        onClick={() => picker.current?.click()}
        title={t("Ajouter des fichiers")}
        aria-label={t("Ajouter des fichiers")}
        className="grid size-8 shrink-0 place-items-center rounded-lg border text-foreground disabled:opacity-50"
      >
        <Upload className="size-4" />
      </button>
      <button
        type="button"
        onClick={() => onQueue(false)}
        title={t("Replier la playlist")}
        aria-label={t("Replier la playlist")}
        className="grid size-8 shrink-0 place-items-center rounded-lg border text-foreground"
      >
        <X className="size-4" />
      </button>
      <input
        ref={picker}
        type="file"
        multiple
        accept={AUDIO_ACCEPT}
        className="hidden"
        onChange={(e) => {
          void sendFiles([...(e.target.files ?? [])])
          e.target.value = ""
        }}
      />
    </div>
  )
  /* A title of the playlist moved, or songs of the library dropped, at `slot` (before the title of
   * this index; the number of titles: at the end). */
  const dropOn = (e: ReactDragEvent, slot: number) => {
    e.preventDefault()
    setDropAt(null)
    const moved = e.dataTransfer.getData(TRACK_TYPE)
    if (moved) {
      const [deck, from] = moved.split(":").map(Number)
      if (deck !== d.id) return
      // Counted once the title is out of its place.
      const to = from - 1 < slot ? slot : slot + 1
      if (to !== from) send("move_track", { track: from, to })
      return
    }
    songsOf(e)
      .then((songs) => {
        if (songs.length) return insertSongs(d, songs, slot + 1)
      })
      .catch((err) => toast.error(errorText(err)))
      .finally(() => qc.invalidateQueries({ queryKey: ["devices"] }))
  }
  const accepts = (e: ReactDragEvent) =>
    usable &&
    (e.dataTransfer.types.includes(TRACK_TYPE) ||
      bringsSongs(e.dataTransfer.types))
  const line = (
    <li aria-hidden className="relative mx-2 h-0">
      <span
        className="absolute inset-x-0 -top-px h-0.5 rounded-full"
        style={{ background: color }}
      />
      <span
        className="absolute -top-[3px] -left-1 size-2 rounded-full"
        style={{ background: color }}
      />
    </li>
  )
  const queueList = (className: string) =>
    !queue.length ? (
      <p
        className={cn(
          "rounded-lg px-2 py-1.5 text-sm text-muted-foreground",
          dropAt !== null && "ring-2"
        )}
        style={
          dropAt !== null ? { ["--tw-ring-color" as string]: color } : undefined
        }
        onDragOver={(e) => {
          if (!accepts(e)) return
          e.preventDefault()
          setDropAt(0)
        }}
        onDragLeave={() => setDropAt(null)}
        onDrop={(e) => dropOn(e, 0)}
      >
        {t(
          "Glissez des titres de la bibliothèque ici, ou déposez des fichiers audio ou vidéo sur la platine."
        )}
      </p>
    ) : (
      <ol
        className={className}
        onDragOver={(e) => {
          if (!accepts(e)) return
          e.preventDefault()
          // Below the last title: at the end.
          if (e.target === e.currentTarget) setDropAt(queue.length)
        }}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null))
            setDropAt(null)
        }}
        onDrop={(e) => dropOn(e, dropAt ?? queue.length)}
      >
        {queue.map((title, i) => {
          const current = track === i + 1
          return (
            <Fragment key={`${i}-${title}`}>
              {dropAt === i && line}
              <li
                draggable={usable}
                onDragStart={(e) => {
                  e.dataTransfer.setData(TRACK_TYPE, `${d.id}:${i + 1}`)
                  e.dataTransfer.effectAllowed = "move"
                }}
                onDragEnd={() => setDropAt(null)}
                onDragOver={(e) => {
                  if (!accepts(e)) return
                  e.preventDefault()
                  e.stopPropagation()
                  const r = e.currentTarget.getBoundingClientRect()
                  setDropAt(e.clientY < r.top + r.height / 2 ? i : i + 1)
                }}
                className="group flex items-center gap-1 rounded-lg hover:bg-muted"
              >
                <GripVertical
                  aria-hidden
                  className="size-3.5 shrink-0 cursor-grab text-muted-foreground opacity-0 group-hover:opacity-100 [@media(hover:none)]:opacity-100"
                />
                <button
                  type="button"
                  disabled={!usable}
                  onClick={() => send("play_track", { track: i + 1 })}
                  className="flex min-w-0 flex-1 items-center gap-2 py-1.5 text-left text-sm disabled:opacity-60"
                  style={current ? { color } : undefined}
                >
                  <span className="w-6 shrink-0 text-right text-xs text-muted-foreground tabular-nums">
                    {current && playing ? "▶" : i + 1}
                  </span>
                  <span className={cn("truncate", current && "font-semibold")}>
                    {title.replace(AUDIO_EXT, "") || t("Sans titre")}
                  </span>
                  {videos[i] && <VideoBadge />}
                </button>
                {s.sync !== undefined && (
                  <TrackColor
                    title={title}
                    color={words(s.track_colors)[i] ?? ""}
                    disabled={!usable}
                    onPick={(c) => send("set_track_color", { title, color: c })}
                  />
                )}
                <button
                  type="button"
                  disabled={!usable}
                  onClick={() => send("remove_track", { track: i + 1 })}
                  title={t("Retirer de la playlist")}
                  aria-label={t("Retirer « {title} » de la playlist", {
                    title: title.replace(AUDIO_EXT, ""),
                  })}
                  className="grid size-7 shrink-0 place-items-center rounded-md text-muted-foreground opacity-0 group-hover:opacity-100 hover:bg-background hover:text-foreground focus-visible:opacity-100 disabled:hidden [@media(hover:none)]:opacity-100"
                >
                  <X className="size-3.5" />
                </button>
              </li>
            </Fragment>
          )
        })}
        {dropAt === queue.length && line}
      </ol>
    )
  const border = `color-mix(in oklch, ${color} 45%, transparent)`
  /* Beside the deck: as high as the console, never higher (its list scrolls). */
  const queueSide = place === "side" && (
    <div
      className="relative min-h-72 rounded-3xl border bg-card"
      style={{ borderColor: border }}
    >
      <div className="absolute inset-0 flex flex-col p-3.5">
        {queueHead}
        {queueList("min-h-0 flex-1 overflow-y-auto")}
      </div>
    </div>
  )
  /* Over the deck, from its outer edge. */
  const queueOver = place === "over" && (
    <div
      className={cn(
        "absolute inset-y-0 z-20 flex w-[min(300px,88%)] flex-col rounded-3xl border bg-card p-3.5 shadow-2xl",
        index === 0 ? "left-0" : "right-0"
      )}
      style={{ borderColor: border }}
    >
      {queueHead}
      {queueList("min-h-0 flex-1 overflow-y-auto")}
    </div>
  )
  const queueUnder = place === "under" && (
    <div className="mt-3 rounded-xl bg-background/60 p-2.5">
      {queueHead}
      {queueList("max-h-56 overflow-y-auto")}
    </div>
  )
  const controls = (
    <div className="flex min-w-0 flex-1 flex-col gap-3">
      <div className="flex items-center gap-2">
        <button
          type="button"
          disabled={!usable}
          onClick={() => send("previous")}
          aria-label={t("Précédent")}
          className="grid size-11 place-items-center rounded-xl border disabled:opacity-50"
        >
          <SkipBack className="size-4" />
        </button>
        <button
          type="button"
          disabled={!usable || !heardSomewhere}
          onClick={() => send("set", { playing: !playing })}
          aria-label={playing ? t("Pause") : t("Lecture")}
          className="grid size-15 place-items-center rounded-2xl text-primary-foreground disabled:opacity-50"
          style={{ background: color }}
        >
          {playing ? (
            <Pause className="size-6 fill-current" />
          ) : (
            <Play className="size-6 fill-current" />
          )}
        </button>
        <button
          type="button"
          disabled={!usable}
          onClick={() => send("next")}
          aria-label={t("Suivant")}
          className="grid size-11 place-items-center rounded-xl border disabled:opacity-50"
        >
          <SkipForward className="size-4" />
        </button>
      </div>
      <div className="rounded-xl bg-background/60 p-2.5">
        {panel === "sound" ? (
          <div className="flex flex-wrap items-end justify-around gap-x-1 gap-y-2">
            {here && (
              <Knob
                label={t("Vitesse")}
                value={Math.round(local.rate * 100)}
                min={RATE_MIN * 100}
                max={RATE_MAX * 100}
                unit=" %"
                log
                travel={360}
                reset={100}
                color={color}
                disabled={!usable}
                onCommit={(v) => webPlayer.setSpeed(index, { rate: v / 100 })}
              />
            )}
            <Knob
              label={t("Graves")}
              value={here && playing ? live.bass : (num(s.bass) ?? 0)}
              min={-10}
              max={10}
              signed
              color={color}
              disabled={!usable || !heardSomewhere}
              onCommit={(v) => send("tone", { bass: v })}
            />
            <Knob
              label={t("Aigus")}
              value={here && playing ? live.treble : (num(s.treble) ?? 0)}
              min={-10}
              max={10}
              signed
              color={color}
              disabled={!usable || !heardSomewhere}
              onCommit={(v) => send("tone", { treble: v })}
            />
            {here ? (
              <Switch
                label={t("Ton fixe")}
                on={local.keepPitch}
                color={color}
                disabled={!usable}
                onChange={(on) => webPlayer.setSpeed(index, { keepPitch: on })}
              />
            ) : (
              <Switch
                label={t("Loudness")}
                on={s.loudness === true}
                color={color}
                disabled={!usable || !zone.length}
                onChange={(on) => send("tone", { loudness: on })}
              />
            )}
          </div>
        ) : panel === "lights" ? (
          <DeckLights d={d} color={color} usable={usable} send={send} />
        ) : (
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              disabled={!usable || !me}
              title={
                me
                  ? undefined
                  : link.connected
                    ? t("Breezone prépare cet appareil…")
                    : t("Cet appareil n'est pas relié à Breezone.")
              }
              onClick={() =>
                me &&
                act.mutate({
                  d,
                  trait: "audio.deck",
                  action: "toggle_speaker",
                  params: { speaker: me.name },
                })
              }
              aria-pressed={here}
              className="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs disabled:opacity-50"
              style={
                here
                  ? {
                      background: color,
                      borderColor: "transparent",
                      color: "var(--color-primary-foreground)",
                      fontWeight: 600,
                    }
                  : undefined
              }
            >
              <Laptop className="size-3.5" />
              {t("Cet appareil")}
            </button>
            <span aria-hidden className="mx-0.5 h-4 w-px bg-border" />
            {speakers.filter((name) => name !== me?.name).length ? (
              speakers
                .filter((name) => name !== me?.name)
                .map((name) => {
                  const mine = zone.includes(name)
                  return (
                    <button
                      key={name}
                      type="button"
                      disabled={!usable}
                      onClick={() => {
                        act.mutate({
                          d,
                          trait: "audio.deck",
                          action: "toggle_speaker",
                          params: { speaker: name },
                        })
                      }}
                      className="rounded-full border px-2.5 py-1 text-xs disabled:opacity-50"
                      style={
                        mine
                          ? {
                              background: color,
                              borderColor: "transparent",
                              color: "var(--color-primary-foreground)",
                              fontWeight: 600,
                            }
                          : undefined
                      }
                    >
                      {name}
                    </button>
                  )
                })
            ) : (
              <span className="text-xs text-muted-foreground">
                {t("Aucune enceinte.")}
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  )
  const jog = (
    <Jog
      letter={letter}
      color={color}
      playing={playing && d.available}
      position={position}
      duration={duration}
      stream={here ? index : null}
      onSeek={(to) => send("seek", { position: to })}
      onDrop={(favorite) => send("play_favorite", { favorite })}
      onSongs={(songs) => {
        addSongs(d, songs)
          .then(() => onQueue(true))
          .catch((e) => toast.error(errorText(e)))
          .finally(() => qc.invalidateQueries({ queryKey: ["devices"] }))
      }}
    />
  )
  return (
    <>
      {index === 0 && queueSide}
      <div
        className={cn(
          "@container relative grid gap-3 rounded-3xl bg-card p-3.5",
          index === 0
            ? "grid-cols-[48px_minmax(0,1fr)]"
            : "grid-cols-[minmax(0,1fr)_48px]",
          dropping && "ring-2"
        )}
        style={dropping ? { ["--tw-ring-color" as string]: color } : undefined}
        onDragOver={(e) => {
          if (!e.dataTransfer.types.includes("Files") || !usable) return
          e.preventDefault()
          setDropping(true)
        }}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null))
            setDropping(false)
        }}
        onDrop={(e) => {
          if (!e.dataTransfer.files.length) return
          e.preventDefault()
          setDropping(false)
          if (!heardSomewhere) {
            toast.error(
              t("Donnez d'abord une enceinte à la platine (bouton ENCEINTES).")
            )
            return
          }
          void filesOf(e)
            .then(sendFiles)
            .catch((err) => toast.error(errorText(err)))
        }}
      >
        {(dropping || sending) && (
          <div className="pointer-events-none absolute inset-0 z-10 grid place-items-center rounded-3xl bg-background/70 text-sm font-semibold">
            {sending
              ? t("Envoi de « {name} »…", { name: sending })
              : t("Déposez pour jouer sur la platine {deck}", { deck: letter })}
          </div>
        )}
        {index === 0 && side}
        <div className="min-w-0">
          <div className="flex items-start gap-2">
            <div className="min-w-0 flex-1">
              <div className="truncate text-lg font-semibold">{title}</div>
              <div
                className={cn(
                  "truncate text-xs",
                  silent || (here && (link.blocked || link.replaced))
                    ? "font-medium text-warning"
                    : "text-muted-foreground"
                )}
              >
                {here && link.replaced ? (
                  <>
                    {t("La lecture est passée dans un autre onglet")}
                    {" · "}
                    <button
                      type="button"
                      className="underline underline-offset-2"
                      onClick={() => webPlayer.playHere()}
                    >
                      {t("Jouer ici")}
                    </button>
                  </>
                ) : here && link.blocked ? (
                  t("Touchez la page pour laisser jouer cet appareil")
                ) : silent ? (
                  t(
                    "Muette : poussez le crossfader vers {deck} ou montez son volume",
                    { deck: letter }
                  )
                ) : (
                  subtitle || " "
                )}
              </div>
            </div>
            {here ? (
              <span className="inline-flex shrink-0 items-center gap-1 rounded-md bg-muted px-2 py-0.5 text-[11px] text-muted-foreground">
                <Laptop className="size-3" />
                {t("Cet appareil")}
              </span>
            ) : (
              !!zone.length && (
                <span className="shrink-0 rounded-md bg-muted px-2 py-0.5 text-[11px] text-muted-foreground">
                  {zone.join(" + ")}
                </span>
              )
            )}
          </div>
          <div className="mt-2 flex justify-between text-[11px] text-muted-foreground tabular-nums">
            <span>{position !== null ? clock(position) : " "}</span>
            <span>
              {position !== null && duration !== null
                ? `−${clock(duration - position)}`
                : ""}
            </span>
          </div>
          <button
            type="button"
            aria-label={t("Aller à")}
            disabled={!usable || duration === null}
            className="relative mt-1 block h-7 w-full overflow-hidden rounded-lg bg-muted disabled:cursor-default"
            onClick={(e) => {
              if (duration === null) return
              const r = e.currentTarget.getBoundingClientRect()
              send("seek", {
                position: Math.round(
                  ((e.clientX - r.left) / r.width) * duration
                ),
              })
            }}
          >
            {position !== null && duration !== null && (
              <>
                <i
                  className="absolute inset-y-0 left-0"
                  style={{
                    width: `${(position / duration) * 100}%`,
                    background: `color-mix(in oklch, ${color} 30%, transparent)`,
                  }}
                />
                <i
                  className="absolute inset-y-0 w-0.5 bg-foreground"
                  style={{ left: `${(position / duration) * 100}%` }}
                />
              </>
            )}
          </button>
          <div
            className={cn(
              "mt-3 flex items-center gap-3",
              index === 1 && "flex-row-reverse"
            )}
          >
            <div className="w-[44%] min-w-32 shrink-0">{jog}</div>
            {controls}
          </div>
          {queueUnder}
        </div>
        {index === 1 && side}
        <div className="col-span-2">
          <Pads d={pads} deck={d} letter={letter} color={color} />
        </div>
        {queueOver}
      </div>
      {index === 1 && queueSide}
    </>
  )
}

/** A fade of the crossfader under way, shown moving here and followed by the decks played here:
 * the server moves only the speakers' volumes, and tells where the crossfader is once it ends.
 * Once there, the position stays until the server says the same, or another one is set. */
const fade = {
  value: null as number | null,
  to: 0,
  timer: 0,
  listeners: new Set<() => void>(),
  subscribe(l: () => void) {
    fade.listeners.add(l)
    return () => fade.listeners.delete(l)
  },
  emit() {
    for (const l of fade.listeners) l()
  },
  start(from: number, to: number, seconds: number) {
    window.clearInterval(fade.timer)
    const start = performance.now()
    const ms = Math.max(0, seconds) * 1000
    fade.to = to
    const step = () => {
      const k = ms ? Math.min(1, (performance.now() - start) / ms) : 1
      fade.value = Math.round(from + (to - from) * k)
      if (k >= 1) window.clearInterval(fade.timer)
      fade.emit()
    }
    step()
    if (ms) fade.timer = window.setInterval(step, 50)
  },
  stop() {
    window.clearInterval(fade.timer)
    if (fade.value === null) return
    fade.value = null
    fade.emit()
  },
}

/** Where the crossfader is: moving during a fade asked here, or a mix this browser plays, else as
 * the table says. */
function useCrossfader(told: number, mixing: number | null) {
  const moving = useSyncExternalStore(fade.subscribe, () => fade.value)
  useEffect(() => {
    if (moving === fade.to && told === fade.to) fade.stop()
  }, [moving, told])
  return moving ?? mixing ?? told
}

/** The table: the volume of each deck, the main volume, the fade, the crossfader. */
function Mixer({
  table,
  decks,
}: {
  table: DeviceView | undefined
  decks: (DeviceView | undefined)[]
}) {
  const act = useAct()
  const s = stateOf(table)
  // A mix this browser plays by itself: the server only tells where it ends.
  const mixing = useMixing()
  const crossfader = useCrossfader(num(s.crossfader) ?? 50, mixing)
  if (!table) return null
  const usable = table.can_control && table.available
  const set = (params: Record<string, unknown>) => {
    if ("crossfader" in params) fade.stop()
    act.mutate({ d: table, trait: "audio.mixer", action: "set", params })
  }
  const fadeTo = (to: number) => {
    fade.start(crossfader, to, num(s.fade_s) ?? 8)
    act.mutate(
      {
        d: table,
        trait: "audio.mixer",
        action: "fade",
        params: { crossfader: to },
      },
      { onError: () => fade.stop() }
    )
  }
  const volume = (i: 0 | 1, v: number) => {
    const d = decks[i]
    if (d)
      act.mutate({
        d,
        trait: "audio.deck",
        action: "set",
        params: { volume: v },
      })
  }
  return (
    <div className="flex flex-col gap-3 rounded-3xl bg-card p-3.5">
      <div className="flex items-center justify-between font-semibold">
        {t("Table")}
        <button
          type="button"
          disabled={!usable}
          onClick={() =>
            // A scenario playing stops with the decks (else its next step plays again).
            typeof s.scenario === "string"
              ? act.mutate({
                  d: table,
                  trait: "audio.mixer",
                  action: "stop_scenario",
                  params: {},
                })
              : decks.forEach((d) => {
                  if (!d) return
                  act.mutate({
                    d,
                    trait: "audio.deck",
                    action: "set",
                    params: { playing: false },
                  })
                })
          }
          className="rounded-full border px-2.5 py-1 text-[11px] font-medium"
        >
          {t("Couper tout")}
        </button>
      </div>
      <div className="flex flex-1 items-stretch justify-around gap-2">
        <div className="flex flex-col items-center gap-1">
          <span className="text-sm font-extrabold text-primary">A</span>
          <Fader
            value={num(stateOf(decks[0]).volume) ?? 0}
            color={DECK_COLOR[0]}
            label={t("Volume de la platine A")}
            disabled={!decks[0]}
            onCommit={(v) => volume(0, v)}
          />
        </div>
        <div className="flex flex-col items-center justify-center gap-4">
          <Knob
            label={t("Général")}
            value={num(s.master) ?? 100}
            min={0}
            max={100}
            unit=" %"
            color={DECK_COLOR[0]}
            disabled={!usable}
            onCommit={(v) => set({ master: v })}
          />
          <Knob
            label={t("Fondu")}
            value={num(s.fade_s) ?? 8}
            min={0}
            max={30}
            unit=" s"
            color={DECK_COLOR[0]}
            disabled={!usable}
            onCommit={(v) => set({ fade_s: v })}
          />
        </div>
        <div className="flex flex-col items-center gap-1">
          <span className="text-sm font-extrabold text-warning">B</span>
          <Fader
            value={num(stateOf(decks[1]).volume) ?? 0}
            color={DECK_COLOR[1]}
            label={t("Volume de la platine B")}
            bars="right"
            disabled={!decks[1]}
            onCommit={(v) => volume(1, v)}
          />
        </div>
      </div>
      <Crossfader
        value={crossfader}
        disabled={!usable}
        onCommit={(v) => set({ crossfader: v })}
      />
      <div className="flex justify-center gap-1.5">
        <button
          type="button"
          disabled={!usable || act.isPending}
          onClick={() => fadeTo(0)}
          className="rounded-xl border px-2.5 py-1.5 text-[11px] font-semibold disabled:opacity-50"
        >
          {t("← Fondu vers A")}
        </button>
        <button
          type="button"
          disabled={!usable || act.isPending}
          onClick={() => fadeTo(100)}
          className="rounded-xl border px-2.5 py-1.5 text-[11px] font-semibold disabled:opacity-50"
        >
          {t("Fondu vers B →")}
        </button>
      </div>
    </div>
  )
}

/** The width of the console's parts: a deck at least, the table, a playlist beside its deck,
 * the space between them. */
const DECK_MIN = 330
const TABLE_W = 250
const QUEUE_W = 260
const GAP = 14

/** The width of an element, followed. */
function useWidth() {
  const ref = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  useEffect(() => {
    const el = ref.current
    if (!el) return
    const seen = new ResizeObserver(([e]) => setWidth(e.contentRect.width))
    seen.observe(el)
    return () => seen.disconnect()
  }, [])
  return [ref, width] as const
}

/** The console of the table: deck A, the table, deck B; the playlists open beside their deck
 * when the width allows, else over it (in a row) or under it (in a column). */
export function AmbianceConsole({
  module,
  parts,
  onLibrary,
}: {
  module: string
  parts: { block: string; reference?: unknown; pads?: unknown }[]
  onLibrary: (deck: 0 | 1) => void
}) {
  const { of } = useTable(module)
  const [ref, width] = useWidth()
  const [open, setOpen] = useState<[boolean, boolean]>([false, false])
  const [last, setLast] = useState<0 | 1>(1)
  const decks = parts.filter((p) => p.block === "deck")
  const mixer = parts.find((p) => p.block === "mixer")
  const deckDevices = decks.map((p) => of(String(p.reference)))
  const speakers = words(stateOf(deckDevices[0] ?? deckDevices[1]).speakers)
  /* This browser offers itself as a speaker as soon as the console shows: any screen may then
   * make it play. */
  useEffect(() => webPlayer.start(), [])
  /* What plays follows here as it changes on other screens, or on this browser told by them. */
  useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: 3000,
  })
  // The console's padding (2 × 14 px) and border taken off.
  const inner = width - 30
  const row = inner >= 2 * DECK_MIN + TABLE_W + 2 * GAP
  const beside = Math.max(
    0,
    Math.floor((inner - 2 * DECK_MIN - TABLE_W - 2 * GAP) / (QUEUE_W + GAP))
  )
  const opened = open.filter(Boolean).length
  const place = (i: 0 | 1): QueuePlace => {
    if (!open[i]) return "closed"
    if (!row) return "under"
    // All beside when they fit, else the one opened last.
    return beside >= opened || (beside >= 1 && last === i) ? "side" : "over"
  }
  const places = [place(0), place(1)] as const
  const toggle = (i: 0 | 1) => (to?: boolean) => {
    const next = to ?? !open[i]
    setOpen((o) => (i === 0 ? [next, o[1]] : [o[0], next]))
    if (next) setLast(i)
  }
  const columns = [
    places[0] === "side" && `${QUEUE_W}px`,
    "minmax(0,1fr)",
    `${TABLE_W}px`,
    "minmax(0,1fr)",
    places[1] === "side" && `${QUEUE_W}px`,
  ]
    .filter(Boolean)
    .join(" ")
  return (
    <div ref={ref} data-ambiance-console>
      <div
        className="grid items-stretch gap-3.5 rounded-[26px] border bg-background/70 p-3.5"
        style={row ? { gridTemplateColumns: columns } : undefined}
      >
        {decks[0] && (
          <Deck
            d={deckDevices[0]}
            pads={of(String(decks[0].pads))}
            index={0}
            speakers={speakers}
            onLibrary={() => onLibrary(0)}
            queue={places[0]}
            onQueue={toggle(0)}
          />
        )}
        {mixer && (
          <Mixer table={of(String(mixer.reference))} decks={deckDevices} />
        )}
        {decks[1] && (
          <Deck
            d={deckDevices[1]}
            pads={of(String(decks[1].pads))}
            index={1}
            speakers={speakers}
            onLibrary={() => onLibrary(1)}
            queue={places[1]}
            onQueue={toggle(1)}
          />
        )}
      </div>
      <ScenarioBar table={mixer ? of(String(mixer.reference)) : undefined} />
    </div>
  )
}

/** Where the speakers reach Breezone is set with the server (Settings › Servers): told here
 * while it is unknown (inside a container). */
function LanAddress() {
  const settings = useQuery({
    queryKey: ["media-settings"],
    queryFn: api.mediaSettings,
  })
  if (!settings.data || settings.data.lan_url) return null
  const admin = currentUser()?.role === "admin"
  return (
    <p className="mt-3 rounded-xl border border-warning/40 bg-warning/5 px-3 py-2 text-sm">
      {t(
        "Pour jouer les fichiers et les albums, les enceintes doivent joindre Breezone sur le réseau local."
      )}{" "}
      {admin ? (
        <Link
          to="/settings?tab=servers"
          className="font-semibold text-primary hover:underline"
        >
          {t("Indiquer son adresse dans Réglages › Serveurs")}
        </Link>
      ) : (
        <span className="text-muted-foreground">
          {t(
            "Un administrateur doit indiquer son adresse dans Réglages › Serveurs."
          )}
        </span>
      )}
    </p>
  )
}

/** The deck buttons « A » / « B » of a line of the library. */
function DeckButtons({
  devices,
  hasSpeaker,
  focus,
  disabled,
  add,
  onLoad,
}: {
  devices: (DeviceView | undefined)[]
  hasSpeaker: boolean[]
  focus: 0 | 1 | null
  disabled?: boolean
  /** They add to the end of the playlist (else they load). */
  add?: boolean
  onLoad: (d: DeviceView) => void
}) {
  return devices.map((d, i) =>
    d ? (
      <button
        key={d.id}
        type="button"
        disabled={disabled || !hasSpeaker[i] || !d.can_control}
        onClick={() => onLoad(d)}
        title={
          add
            ? t("Ajouter à la playlist de {letter}", {
                letter: i === 0 ? "A" : "B",
              })
            : undefined
        }
        className={cn(
          "rounded-lg border px-2.5 py-1 text-[11px] font-bold disabled:opacity-40",
          i === 0 ? "text-primary" : "text-warning",
          focus === i && "ring-2 ring-current"
        )}
      >
        {i === 0 ? "A" : "B"}
      </button>
    ) : null
  )
}

/** What else a title of the library can do: play now on a deck, or right after its title playing. */
function SongMenu({
  devices,
  hasSpeaker,
  disabled,
  onPlay,
  onNext,
}: {
  devices: (DeviceView | undefined)[]
  hasSpeaker: boolean[]
  disabled?: boolean
  onPlay: (d: DeviceView) => void
  onNext: (d: DeviceView) => void
}) {
  const usable = devices.flatMap((d, i) =>
    d && hasSpeaker[i] && d.can_control
      ? [{ d, letter: i === 0 ? "A" : "B" }]
      : []
  )
  if (!usable.length) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          disabled={disabled}
          aria-label={t("Plus de choix")}
          className="grid size-7 shrink-0 place-items-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-40"
        >
          <MoreHorizontal className="size-4" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {usable.map(({ d, letter }) => (
          <DropdownMenuItem key={`p${d.id}`} onSelect={() => onPlay(d)}>
            <Play /> {t("Jouer maintenant sur {letter}", { letter })}
          </DropdownMenuItem>
        ))}
        {usable.map(({ d, letter }) => (
          <DropdownMenuItem key={`n${d.id}`} onSelect={() => onNext(d)}>
            <ListMusic />{" "}
            {t("Jouer après le titre en cours sur {letter}", { letter })}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** The albums of the folder the module offers, read only: its folders, then its songs. */
function FolderBrowser({
  module,
  devices,
  hasSpeaker,
  focus,
  search,
  path,
  onPath,
}: {
  module: string
  devices: (DeviceView | undefined)[]
  hasSpeaker: boolean[]
  focus: 0 | 1 | null
  search: string
  path: string
  onPath: (path: string) => void
}) {
  const qc = useQueryClient()
  const folder = useQuery({
    queryKey: ["media-folder", module, path],
    queryFn: () => api.mediaFolder(module, path),
  })
  const [loading, setLoading] = useState(false)
  const songs = (folder.data?.tracks ?? []).map((s) => ({
    url: s.url,
    title: s.title,
  }))
  /* « A » / « B » add to the end of the playlist; replacing what plays is asked in the menu of a
   * title (play now, or after the title playing). */
  const load = async (task: () => Promise<void>) => {
    setLoading(true)
    try {
      await task()
    } catch (e) {
      toast.error(errorText(e))
    } finally {
      setLoading(false)
      qc.invalidateQueries({ queryKey: ["devices"] })
    }
  }
  const crumbs = path ? path.split("/") : []
  const match = (name: string) =>
    name.toLowerCase().includes(search.trim().toLowerCase())
  const folders = (folder.data?.folders ?? []).filter(match)
  const tracks = (folder.data?.tracks ?? []).filter(
    (s) => match(s.name) || match(s.title)
  )
  return (
    <div className="mt-3">
      <div className="flex flex-wrap items-center gap-1 text-sm">
        {["", ...crumbs].map((c, i) => {
          const to = crumbs.slice(0, i).join("/")
          const last = i === crumbs.length
          return (
            <span key={to} className="flex items-center gap-1">
              {i > 0 && (
                <ChevronRight className="size-3.5 text-muted-foreground" />
              )}
              <button
                type="button"
                disabled={last}
                onClick={() => onPath(to)}
                className={cn(
                  "rounded px-1",
                  last
                    ? "font-semibold"
                    : "text-muted-foreground hover:underline"
                )}
              >
                {c || t("Albums")}
              </button>
            </span>
          )
        })}
        {!!folder.data?.tracks.length && (
          <span className="flex flex-1 items-center justify-end gap-2 text-xs text-muted-foreground">
            {tn(folder.data.tracks.length, "{n} titre", "{n} titres")}
            <span>{t("Tout ajouter")}</span>
            <DeckButtons
              devices={devices}
              hasSpeaker={hasSpeaker}
              focus={focus}
              disabled={loading || !songs.length}
              add
              onLoad={(d) => void load(() => addSongs(d, songs))}
            />
          </span>
        )}
      </div>
      {folder.isError || folder.data?.problem ? (
        <p className="mt-3 rounded-xl border border-warning/40 bg-warning/5 px-3 py-2 text-sm">
          {folder.data?.problem ?? errorText(folder.error)}
        </p>
      ) : folder.data && !folders.length && !tracks.length ? (
        <p className="mt-3 text-sm text-muted-foreground">
          {search.trim()
            ? t("Rien ne correspond.")
            : t("Ni dossier ni fichier audio ici.")}
        </p>
      ) : (
        <div className="mt-2 grid gap-x-6 md:grid-cols-2">
          {folders.map((f) => (
            <button
              key={`d-${f}`}
              type="button"
              draggable
              onDragStart={(e) =>
                e.dataTransfer.setData(
                  FOLDER_TYPE,
                  JSON.stringify({ module, path: path ? `${path}/${f}` : f })
                )
              }
              onClick={() => onPath(path ? `${path}/${f}` : f)}
              className="flex cursor-grab items-center gap-3 border-t px-1.5 py-2 text-left text-sm first:border-t-0 hover:bg-muted/50 md:[&:nth-child(2)]:border-t-0"
            >
              <Folder className="size-4 shrink-0 text-muted-foreground" />
              <span className="min-w-0 flex-1 truncate">{f}</span>
              <ChevronRight className="size-4 shrink-0 text-muted-foreground" />
            </button>
          ))}
          {tracks.map((s) => {
            const from = songs.findIndex((x) => x.url === s.url)
            return (
              <div
                key={`t-${s.name}`}
                draggable={from >= 0}
                onDragStart={(e) =>
                  e.dataTransfer.setData(
                    SONGS_TYPE,
                    JSON.stringify([songs[from]])
                  )
                }
                title={s.name}
                className="flex cursor-grab items-center gap-3 border-t px-1.5 py-2 text-sm first:border-t-0 hover:bg-muted/50 md:[&:nth-child(2)]:border-t-0"
              >
                {isVideo(s.url) ? (
                  <Film className="size-4 shrink-0 text-muted-foreground" />
                ) : (
                  <Music className="size-4 shrink-0 text-muted-foreground" />
                )}
                <span className="min-w-0 flex-1 truncate">{s.title}</span>
                {isVideo(s.url) && <VideoBadge />}
                <SongMenu
                  devices={devices}
                  hasSpeaker={hasSpeaker}
                  disabled={loading || from < 0}
                  onPlay={(d) =>
                    void load(() => playSongs(d, songs.slice(from)))
                  }
                  onNext={(d) =>
                    void load(() =>
                      insertSongs(
                        d,
                        [songs[from]],
                        (num(stateOf(d).track) ?? 0) + 1
                      )
                    )
                  }
                />
                <DeckButtons
                  devices={devices}
                  hasSpeaker={hasSpeaker}
                  focus={focus}
                  disabled={loading || from < 0}
                  add
                  onLoad={(d) => void load(() => addSongs(d, [songs[from]]))}
                />
              </div>
            )
          })}
        </div>
      )}
      {folder.data?.truncated && (
        <p className="mt-2 text-xs text-muted-foreground">
          {t(
            "Dossier trop grand : seules les 2 000 premières entrées sont affichées."
          )}
        </p>
      )}
    </div>
  )
}

/** Reads the folder of the library again, turning while the folders come back. */
function RescanButton({ onClick }: { onClick: () => void }) {
  const reading = useIsFetching({ queryKey: ["media-folder"] }) > 0
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={reading}
      aria-label={t("Actualiser")}
      title={t("Actualiser")}
      className="grid size-9 place-items-center rounded-xl border text-muted-foreground hover:text-foreground disabled:opacity-70"
    >
      <RefreshCw className={cn("size-4", reading && "animate-spin")} />
    </button>
  )
}

type FavoriteItem = { title: string; art: string; service: string }

/** The favourites of the household, as a deck tells them: each with its cover and its service
 * ("" when unknown), in the order of the Sonos app. */
function favoritesOf(decks: (DeviceView | undefined)[]): FavoriteItem[] {
  const seen = new Map<string, FavoriteItem>()
  for (const d of decks) {
    const s = stateOf(d)
    const arts = words(s.favorite_arts)
    const services = words(s.favorite_services)
    words(s.favorites).forEach((title, i) => {
      if (!seen.has(title))
        seen.set(title, {
          title,
          art: arts[i] ?? "",
          service: services[i] ?? "",
        })
    })
  }
  return [...seen.values()]
}

/** The music services by their name in the Sonos app; the household's own, in words. */
const SERVICES: Record<string, string> = {
  spotify: "Spotify",
  deezer: "Deezer",
  tunein: "TuneIn",
  apple_music: "Apple Music",
  amazon_music: "Amazon Music",
  youtube_music: "YouTube Music",
  soundcloud: "SoundCloud",
  sonos_radio: "Sonos Radio",
}

function serviceName(id: string) {
  if (id === "library") return t("Bibliothèque")
  if (id === "radio") return t("Radio")
  return SERVICES[id] ?? t("Autre")
}

/** The cover of a favourite, or the sign of what it is when it has none (or it cannot be shown:
 * a cover of the speaker on a page served in HTTPS). */
function FavoriteCover({ art, service }: { art: string; service: string }) {
  const [broken, setBroken] = useState(false)
  if (art && !broken)
    return (
      <img
        src={art}
        alt=""
        loading="lazy"
        referrerPolicy="no-referrer"
        onError={() => setBroken(true)}
        className="size-10 shrink-0 rounded-md bg-muted object-cover"
      />
    )
  const Icon = service === "radio" || service === "tunein" ? Radio : Music
  return (
    <span className="grid size-10 shrink-0 place-items-center rounded-md bg-muted text-muted-foreground">
      <Icon className="size-4" />
    </span>
  )
}

/** The music to load on the decks: the favourites of the speakers and the albums of the folder
 * the module offers (dragged on a wheel, or « A » / « B »). */
export function MusicLibrary({
  module,
  decks,
  focus,
}: {
  module: string
  decks: string[]
  focus: 0 | 1 | null
}) {
  const { of } = useTable(module)
  const act = useAct()
  const qc = useQueryClient()
  const [search, setSearch] = useState("")
  const [chosen, setChosen] = useState<
    "favorites" | "folder" | "scenarios" | null
  >(null)
  const [path, setPath] = useState("")
  const root = useQuery({
    queryKey: ["media-folder", module, ""],
    queryFn: () => api.mediaFolder(module, ""),
  })
  const hasFolder = root.data?.configured === true
  const tab = chosen ?? (hasFolder ? "folder" : "favorites")
  const devices = decks.map((r) => of(r))
  // The table of the same module keeps the scenarios (a tab of its own when it has them).
  const table = of("table")
  const scenarios = scenariosOf(table) !== null
  const [service, setService] = useState<string | null>(null)
  const all = favoritesOf(devices)
  const services = [...new Set(all.map((f) => f.service))]
  const favorites = all.filter(
    (f) =>
      (service === null || f.service === service) &&
      f.title.toLowerCase().includes(search.trim().toLowerCase())
  )
  const hasZone = devices.map((d) => words(stateOf(d).zone_speakers).length > 0)
  /* The songs and the favourites go to a deck with speakers (this browser among them). */
  const hasSpeaker = hasZone
  const tabButton = (
    id: "favorites" | "folder" | "scenarios",
    label: string
  ) => (
    <button
      type="button"
      onClick={() => {
        setChosen(id)
        setSearch("")
      }}
      className={cn(
        "rounded-full px-3 py-1 text-xs font-semibold",
        tab === id
          ? "bg-primary text-primary-foreground"
          : "border text-muted-foreground"
      )}
    >
      {label}
    </button>
  )
  return (
    <div id="ambiance-library" className="rounded-3xl border bg-card p-4">
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="flex-1 font-semibold">
          {t("Bibliothèque")}
          <span className="ml-2 text-xs font-normal text-muted-foreground">
            {focus === null
              ? t("charger sur la platine A ou B")
              : t("charger sur la platine {deck}", {
                  deck: focus === 0 ? "A" : "B",
                })}
          </span>
        </h2>
        {hasFolder || scenarios ? (
          <>
            {hasFolder && tabButton("folder", t("Albums"))}
            {tabButton("favorites", t("Favoris"))}
            {scenarios && tabButton("scenarios", t("Scénarios"))}
          </>
        ) : (
          <span className="rounded-full bg-primary px-3 py-1 text-xs font-semibold text-primary-foreground">
            {t("Favoris")}
          </span>
        )}
        <input
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder={
            tab === "folder"
              ? t("Chercher dans ce dossier…")
              : tab === "scenarios"
                ? t("Chercher un scénario…")
                : t("Chercher un favori…")
          }
          className="h-9 w-64 max-w-full rounded-xl border bg-transparent px-3 text-sm"
        />
        {/* The folder read again: albums added since. */}
        {tab === "folder" && (
          <RescanButton
            onClick={() =>
              qc.invalidateQueries({ queryKey: ["media-folder", module] })
            }
          />
        )}
      </div>
      <LanAddress />
      {tab === "scenarios" ? (
        <ScenarioList
          module={module}
          table={table}
          decks={devices}
          search={search}
        />
      ) : tab === "folder" && root.data?.problem ? (
        <p className="mt-3 rounded-xl border border-warning/40 bg-warning/5 px-3 py-2 text-sm">
          {root.data.problem}
        </p>
      ) : !hasSpeaker.some(Boolean) ? (
        <p className="mt-3 text-sm text-muted-foreground">
          {tab === "folder"
            ? t(
                "Donnez d'abord une enceinte à une platine (bouton ENCEINTES) pour y jouer les albums."
              )
            : t(
                "Donnez d'abord une enceinte à une platine (bouton ENCEINTES) : ses favoris s'affichent ici."
              )}
        </p>
      ) : tab === "folder" ? (
        <FolderBrowser
          module={module}
          devices={devices}
          hasSpeaker={hasSpeaker}
          focus={focus}
          search={search}
          path={path}
          onPath={(p) => {
            setPath(p)
            setSearch("")
          }}
        />
      ) : !favorites.length ? (
        <p className="mt-3 text-sm text-muted-foreground">
          {t("Aucun favori.")}
        </p>
      ) : (
        <>
          {services.length > 1 && (
            <div className="mt-3 flex flex-wrap gap-1.5">
              {[null, ...services].map((id) => (
                <button
                  key={id ?? ""}
                  type="button"
                  onClick={() => setService(id)}
                  aria-pressed={service === id}
                  className={cn(
                    "rounded-full border px-2.5 py-0.5 text-[11px] font-medium",
                    service === id
                      ? "border-foreground text-foreground"
                      : "text-muted-foreground"
                  )}
                >
                  {id === null ? t("Tout") : serviceName(id)}
                </button>
              ))}
            </div>
          )}
          <div className="mt-2 grid gap-x-6 md:grid-cols-2">
            {favorites.map(({ title: f, art, service: from }) => (
              <div
                key={f}
                draggable
                onDragStart={(e) => e.dataTransfer.setData(FAVORITE_TYPE, f)}
                title={t("Glisser sur une platine")}
                className="flex cursor-grab items-center gap-3 border-t px-1.5 py-2 text-sm first:border-t-0 hover:bg-muted/50 md:[&:nth-child(2)]:border-t-0"
              >
                <FavoriteCover art={art} service={from} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate">{f}</span>
                  {from && (
                    <span className="block truncate text-xs text-muted-foreground">
                      {serviceName(from)}
                    </span>
                  )}
                </span>
                <DeckButtons
                  devices={devices}
                  hasSpeaker={hasZone}
                  focus={focus}
                  onLoad={(d) =>
                    act.mutate({
                      d,
                      trait: "audio.deck",
                      action: "play_favorite",
                      params: { favorite: f },
                    })
                  }
                />
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  )
}

/** The speakers of the home for the stage (`devices` of kind speaker, `style: "stage"`). */
export const speakersOf = (devices: DeviceView[] | undefined) =>
  (devices ?? []).filter((d) => deviceType(d).id === "speaker")
