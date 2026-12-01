import {
  useEffect,
  useId,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ChevronRight,
  Folder,
  ListMusic,
  Music,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  Speaker,
  Upload,
  Volume2,
  X,
} from "lucide-react"
import { Link } from "react-router"
import { toast } from "sonner"
import type { DeviceView } from "@/lib/api"
import { api, ApiError, currentUser } from "@/lib/api"
import { deviceType } from "@/lib/device-icons"
import { errorText } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { glow, type LightLook } from "@/lib/light-color"
import { cn } from "@/lib/utils"

/* The page of the table of ambience: its speakers drawn as speakers, the lights as spots on the
 * sides of the page, the console (two decks, the table) and the music to load. */

type State = Record<string, unknown>
const stateOf = (d: DeviceView | undefined): State => (d?.state ?? {}) as State
const num = (v: unknown) => (typeof v === "number" ? v : null)
const words = (v: unknown) =>
  Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []
const text = (v: unknown) => (typeof v === "string" && v ? v : null)

/** What a speaker plays among the files dropped. */
const AUDIO_ACCEPT = ".mp3,.m4a,.aac,.flac,.wav,.ogg,audio/*"
const AUDIO_EXT = /\.(mp3|m4a|aac|flac|wav|ogg)$/i
const isAudio = (f: File) => AUDIO_EXT.test(f.name)

/** What a line of the library carries when dragged on a wheel: a favourite, or songs of the folder. */
const FAVORITE_TYPE = "text/x-breezone-favorite"
const SONGS_TYPE = "text/x-breezone-songs"
type Song = { url: string; title: string }

/** Songs on a deck: the first played at once (its queue emptied), the others after it. */
async function loadSongs(d: DeviceView, songs: Song[]) {
  for (const [i, song] of songs.entries())
    await api.act(d.id, "audio.deck", i === 0 ? "play_url" : "queue_url", song)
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

/** Columns of coloured cells and their reflection behind the speakers, moving while one plays
 * (higher as its volume rises), dying down when all stop. Sonos does not give the sound itself:
 * an animation, not the spectrum of the track. */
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
      shown += (target.current - shown) * 0.04
      t += still ? 0 : 0.016
      if (shown > 0.01) {
        const cw = w / columns
        const base = h * 0.72
        const cell = h * 0.035
        for (let i = 0; i < columns; i++) {
          const wave =
            0.25 +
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

/** The speakers of the home on a stage, each with the deck that plays on it. */
export function SpeakerStage({
  speakers,
  module,
}: {
  speakers: DeviceView[]
  module: string
}) {
  const { of } = useTable(module)
  const zones = [of("deck_a"), of("deck_b")].map((d) =>
    words(stateOf(d).zone_speakers)
  )
  const deckOf = (name: string): 0 | 1 | null =>
    zones[0].includes(name) ? 0 : zones[1].includes(name) ? 1 : null
  if (!speakers.length)
    return (
      <p className="text-sm text-muted-foreground">{t("Aucune enceinte.")}</p>
    )
  // The loudest speaker that plays sets how high the columns go.
  const level = Math.max(
    0,
    ...speakers
      .filter((d) => d.available && stateOf(d).playing === true)
      .map((d) => 0.45 + 0.55 * ((num(stateOf(d).volume) ?? 50) / 100))
  )
  return (
    <div className="relative flex flex-wrap items-end justify-around gap-6 overflow-hidden rounded-3xl bg-[radial-gradient(ellipse_at_50%_100%,var(--color-muted),transparent_70%)] px-4 pt-6 pb-4">
      <Equalizer level={level} />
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
        fill={lit ? color : "oklch(0.3 0.01 262)"}
      />
    </svg>
  )
}

/** A light as a spot: lit, it throws its colour on the page; a click switches it, a drag on its name sets its brightness. */
function Spot({
  d,
  side,
  top,
}: {
  d: DeviceView
  side: "l" | "r"
  top?: number
}) {
  const act = useAct()
  const s = stateOf(d)
  const on = s.on === true && d.available
  const color = glow(s as LightLook)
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
          className="absolute top-5 h-[560px] w-[820px] mix-blend-screen blur-[26px] transition-opacity duration-500"
          style={{
            marginTop: -280,
            opacity: on ? (brightness / 100) * 0.5 : 0,
            [side === "l" ? "left" : "right"]: 50,
            transformOrigin: side === "l" ? "0 50%" : "100% 50%",
            transform: `rotate(${side === "l" ? 18 : -18}deg)`,
          }}
        >
          <i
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
        <SpotDrawing lit={on} color={color} />
      </button>
      <div
        onPointerDown={setBrightness}
        className={cn(
          "pointer-events-auto mt-1 cursor-ns-resize touch-none text-[11px] leading-tight text-muted-foreground select-none",
          side === "r" && "text-right"
        )}
        title={t("Glisser vers le haut ou le bas pour régler l'intensité")}
      >
        <b className="block truncate font-semibold text-foreground">{d.name}</b>
        {on ? `${brightness} %` : t("éteinte")}
      </div>
    </div>
  )
}

/** The lights as spots on both sides of a wide page (a row of spots on a narrow one), and the scenes. */
export function LightSpots({ lights }: { lights: DeviceView[] }) {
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
  const sides = lights.map((d, i) => ({
    d,
    side: (i % 2 === 0 ? "l" : "r") as "l" | "r",
    top: 120 + Math.floor(i / 2) * 330,
  }))
  return (
    <>
      <div className="pointer-events-none absolute inset-0 z-10 hidden overflow-hidden xl:block">
        {sides.map(({ d, side, top }) => (
          <Spot key={d.id} d={d} side={side} top={top} />
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-3 xl:justify-end">
        <div className="flex gap-3 overflow-x-auto xl:hidden">
          {lights.map((d) => (
            <Spot key={d.id} d={d} side="l" />
          ))}
        </div>
        {!!scenes.data?.length && (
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

/** A rotary knob: drag up or down; its value is sent when let go. */
function Knob({
  label,
  value,
  min,
  max,
  unit = "",
  signed = false,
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
  color: string
  disabled?: boolean
  onCommit: (v: number) => void
}) {
  const [draft, setDraft] = useState<number | null>(null)
  const v = draft ?? value
  const angle = ((v - min) / (max - min)) * 270 - 135
  const shown = `${signed && v > 0 ? "+" : ""}${String(v).replace("-", "−")}${unit}`
  return (
    <div className="flex flex-col items-center gap-1 text-[10px] tracking-wider text-muted-foreground uppercase">
      <span>{label}</span>
      <button
        type="button"
        disabled={disabled}
        aria-label={`${label} : ${shown}`}
        className="relative size-11 cursor-ns-resize touch-none rounded-full border-2 border-border bg-[radial-gradient(circle_at_40%_35%,oklch(0.32_0.03_262),oklch(0.2_0.02_262))] disabled:opacity-50"
        onPointerDown={(e) => {
          if (disabled) return
          const y0 = e.clientY
          let next = value
          drag(
            e,
            (ev) => {
              next = Math.round(
                Math.max(
                  min,
                  Math.min(max, value + ((y0 - ev.clientY) / 120) * (max - min))
                )
              )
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
  const [draft, setDraft] = useState<number | null>(null)
  const v = draft ?? value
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
            if (e.key === "ArrowUp") onCommit(Math.min(100, value + 5))
            if (e.key === "ArrowDown") onCommit(Math.max(0, value - 5))
          }}
          onPointerDown={(e) => {
            const el = e.currentTarget
            let next = value
            drag(
              e,
              (ev) => {
                const r = el.getBoundingClientRect()
                next = Math.round(
                  Math.max(
                    0,
                    Math.min(100, (1 - (ev.clientY - r.top) / r.height) * 100)
                  )
                )
                setDraft(next)
              },
              () => {
                setDraft(null)
                if (next !== value) onCommit(next)
              }
            )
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
  const [draft, setDraft] = useState<number | null>(null)
  const v = draft ?? value
  return (
    <div>
      <div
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
          if (e.key === "ArrowLeft") onCommit(Math.max(0, value - 5))
          if (e.key === "ArrowRight") onCommit(Math.min(100, value + 5))
        }}
        onPointerDown={(e) => {
          const el = e.currentTarget
          let next = value
          drag(
            e,
            (ev) => {
              const r = el.getBoundingClientRect()
              next = Math.round(
                Math.max(
                  0,
                  Math.min(100, ((ev.clientX - r.left) / r.width) * 100)
                )
              )
              setDraft(next)
            },
            () => {
              setDraft(null)
              if (next !== value) onCommit(next)
            }
          )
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

/** The wheel of a deck: it turns while the deck plays; turned by hand, it moves within the track
 * (a turn is 20 s), and the speakers go there once it is let go. A favourite dropped on it is loaded. */
function Jog({
  letter,
  color,
  playing,
  position,
  duration,
  onSeek,
  onDrop,
  onSongs,
}: {
  letter: string
  color: string
  playing: boolean
  position: number | null
  duration: number | null
  onSeek: (to: number) => void
  onDrop: (favorite: string) => void
  onSongs: (songs: Song[]) => void
}) {
  const [turned, setTurned] = useState(0)
  const [shift, setShift] = useState<number | null>(null)
  const [over, setOver] = useState(false)
  const center = useRef<[number, number]>([0, 0])
  const canSeek = position !== null && duration !== null
  const target =
    shift === null || position === null
      ? null
      : Math.max(0, Math.min(duration ?? 0, position + shift))
  return (
    <div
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
        if (!types.includes(FAVORITE_TYPE) && !types.includes(SONGS_TYPE))
          return
        e.preventDefault()
        setOver(true)
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault()
        setOver(false)
        const f = e.dataTransfer.getData(FAVORITE_TYPE)
        if (f) return onDrop(f)
        try {
          const songs: unknown = JSON.parse(
            e.dataTransfer.getData(SONGS_TYPE) || "[]"
          )
          if (Array.isArray(songs) && songs.length) onSongs(songs as Song[])
        } catch {
          // Not songs of the library.
        }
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
            playing && shift === null && "animate-[spin_1.8s_linear_infinite]"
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
function Pads({ d, color }: { d: DeviceView | undefined; color: string }) {
  const act = useAct()
  if (!d) return null
  const s = stateOf(d)
  const labels = words(s.labels)
  const colors = words(s.colors)
  const count = Math.max(1, num(s.buttons) ?? 8)
  return (
    <div className="grid grid-cols-4 gap-2 rounded-2xl bg-black/30 p-2 shadow-[inset_0_2px_6px_#000a] @xl:grid-cols-8">
      {Array.from({ length: count }, (_, i) => {
        const own = /^#[0-9a-f]{6}$/i.test(colors[i] ?? "") ? colors[i] : null
        const empty = !own && !labels[i]
        return (
          <button
            key={i}
            type="button"
            disabled={!d.can_control || !d.available}
            onClick={() =>
              act.mutate({
                d,
                trait: "button",
                action: "press",
                params: { button: i + 1, press: "single" },
              })
            }
            data-empty={empty || undefined}
            className="fz-pad flex h-12 flex-col justify-between overflow-hidden rounded-xl p-1.5 text-left text-[10.5px] leading-tight font-bold disabled:opacity-50"
            style={{ ["--c" as string]: own ?? color }}
          >
            <span className="text-[11px] leading-none opacity-70">
              {empty ? "+" : ""}
            </span>
            <span className="truncate">
              {labels[i] || t("Pad {n}", { n: i + 1 })}
            </span>
          </button>
        )
      })}
    </div>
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
  const [panel, setPanel] = useState<"sound" | "speakers">("sound")
  const showQueue = place !== "closed"
  const [dropping, setDropping] = useState(false)
  const [sending, setSending] = useState<string | null>(null)
  const picker = useRef<HTMLInputElement>(null)
  const st = stateOf(d)
  const position = usePosition(num(st.track_position), st.playing === true)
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
    let first = stateOf(d).playing !== true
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
      if (e instanceof ApiError && e.data.code === "lan_url")
        qc.invalidateQueries({ queryKey: ["media-settings"] })
      toast.error(errorText(e))
    } finally {
      setSending(null)
      qc.invalidateQueries({ queryKey: ["devices"] })
    }
  }
  const color = DECK_COLOR[index]
  const letter = index === 0 ? "A" : "B"
  const s = stateOf(d)
  const playing = s.playing === true
  const duration = num(s.track_duration)
  const zone = words(s.zone_speakers)
  const usable = d.can_control && d.available
  const send = (action: string, params: Record<string, unknown> = {}) =>
    act.mutate({ d, trait: "audio.deck", action, params })
  const title =
    text(s.title) ??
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
    </div>
  )
  const queue = words(s.queue)
  const track = num(s.track)
  const queueHead = (
    <div className="mb-1.5 flex items-center gap-2 text-xs text-muted-foreground">
      <ListMusic className="size-4 shrink-0" style={{ color }} />
      <span className="flex-1 truncate">
        {tn(queue.length, "{n} titre", "{n} titres")}
      </span>
      <button
        type="button"
        disabled={!usable || !zone.length || sending !== null}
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
  const queueList = (className: string) =>
    !queue.length ? (
      <p className="px-2 py-1.5 text-sm text-muted-foreground">
        {t("Déposez des fichiers audio sur la platine, ou ajoutez-les.")}
      </p>
    ) : (
      <ol className={className}>
        {queue.map((title, i) => {
          const current = track === i + 1
          return (
            <li key={`${i}-${title}`}>
              <button
                type="button"
                disabled={!usable}
                onClick={() => send("play_track", { track: i + 1 })}
                className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-muted disabled:opacity-60"
                style={current ? { color } : undefined}
              >
                <span className="w-6 shrink-0 text-right text-xs text-muted-foreground tabular-nums">
                  {current && playing ? "▶" : i + 1}
                </span>
                <span className={cn("truncate", current && "font-semibold")}>
                  {title.replace(AUDIO_EXT, "") || t("Sans titre")}
                </span>
              </button>
            </li>
          )
        })}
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
          disabled={!usable || !zone.length}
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
            <Knob
              label={t("Graves")}
              value={num(s.bass) ?? 0}
              min={-10}
              max={10}
              signed
              color={color}
              disabled={!usable || !zone.length}
              onCommit={(v) => send("tone", { bass: v })}
            />
            <Knob
              label={t("Aigus")}
              value={num(s.treble) ?? 0}
              min={-10}
              max={10}
              signed
              color={color}
              disabled={!usable || !zone.length}
              onCommit={(v) => send("tone", { treble: v })}
            />
            <div className="flex flex-col items-center gap-1 text-[10px] tracking-wider text-muted-foreground uppercase">
              <span>{t("Loudness")}</span>
              <button
                type="button"
                role="switch"
                aria-checked={s.loudness === true}
                aria-label={t("Loudness")}
                disabled={!usable || !zone.length}
                onClick={() => send("tone", { loudness: s.loudness !== true })}
                className="relative my-2.5 h-6 w-10 rounded-full border disabled:opacity-50"
                style={{
                  background:
                    s.loudness === true ? color : "var(--color-muted)",
                }}
              >
                <i
                  className={cn(
                    "absolute top-0.5 size-4 rounded-full bg-background transition-all",
                    s.loudness === true ? "left-5" : "left-0.5"
                  )}
                />
              </button>
              <b className="text-[11px]">&nbsp;</b>
            </div>
          </div>
        ) : (
          <div className="flex flex-wrap gap-1.5">
            {speakers.length ? (
              speakers.map((name) => {
                const mine = zone.includes(name)
                return (
                  <button
                    key={name}
                    type="button"
                    disabled={!usable}
                    onClick={() => send("toggle_speaker", { speaker: name })}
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
      onSeek={(to) => send("seek", { position: to })}
      onDrop={(favorite) => send("play_favorite", { favorite })}
      onSongs={(songs) => {
        loadSongs(d, songs)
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
          if (!zone.length) {
            toast.error(
              t("Donnez d'abord une enceinte à la platine (bouton ENCEINTES).")
            )
            return
          }
          void sendFiles([...e.dataTransfer.files])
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
              <div className="truncate text-xs text-muted-foreground">
                {subtitle || " "}
              </div>
            </div>
            {!!zone.length && (
              <span className="shrink-0 rounded-md bg-muted px-2 py-0.5 text-[11px] text-muted-foreground">
                {zone.join(" + ")}
              </span>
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
          <Pads d={pads} color={color} />
        </div>
        {queueOver}
      </div>
      {index === 1 && queueSide}
    </>
  )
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
  if (!table) return null
  const s = stateOf(table)
  const usable = table.can_control && table.available
  const set = (params: Record<string, unknown>) =>
    act.mutate({ d: table, trait: "audio.mixer", action: "set", params })
  const fade = (to: number) =>
    act.mutate({
      d: table,
      trait: "audio.mixer",
      action: "fade",
      params: { crossfader: to },
    })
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
            decks.forEach(
              (d) =>
                d &&
                act.mutate({
                  d,
                  trait: "audio.deck",
                  action: "set",
                  params: { playing: false },
                })
            )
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
        value={num(s.crossfader) ?? 50}
        disabled={!usable}
        onCommit={(v) => set({ crossfader: v })}
      />
      <div className="flex justify-center gap-1.5">
        <button
          type="button"
          disabled={!usable || act.isPending}
          onClick={() => fade(0)}
          className="rounded-xl border px-2.5 py-1.5 text-[11px] font-semibold disabled:opacity-50"
        >
          {t("← Fondu vers A")}
        </button>
        <button
          type="button"
          disabled={!usable || act.isPending}
          onClick={() => fade(100)}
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
    <div ref={ref}>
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
  onLoad,
}: {
  devices: (DeviceView | undefined)[]
  hasSpeaker: boolean[]
  focus: 0 | 1 | null
  disabled?: boolean
  onLoad: (d: DeviceView) => void
}) {
  return devices.map((d, i) =>
    d ? (
      <button
        key={d.id}
        type="button"
        disabled={disabled || !hasSpeaker[i] || !d.can_control}
        onClick={() => onLoad(d)}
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
  const songs = (folder.data?.tracks ?? []).flatMap((s) =>
    s.url ? [{ url: s.url, title: s.title }] : []
  )
  const load = async (d: DeviceView, from: number) => {
    setLoading(true)
    try {
      await loadSongs(d, songs.slice(from))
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
            <span>{t("Tout jouer")}</span>
            <DeckButtons
              devices={devices}
              hasSpeaker={hasSpeaker}
              focus={focus}
              disabled={loading || !songs.length}
              onLoad={(d) => void load(d, 0)}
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
              onClick={() => onPath(path ? `${path}/${f}` : f)}
              className="flex items-center gap-3 border-t px-1.5 py-2 text-left text-sm first:border-t-0 hover:bg-muted/50 md:[&:nth-child(2)]:border-t-0"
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
                    JSON.stringify(songs.slice(from))
                  )
                }
                title={s.name}
                className="flex cursor-grab items-center gap-3 border-t px-1.5 py-2 text-sm first:border-t-0 hover:bg-muted/50 md:[&:nth-child(2)]:border-t-0"
              >
                <Music className="size-4 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1 truncate">{s.title}</span>
                <DeckButtons
                  devices={devices}
                  hasSpeaker={hasSpeaker}
                  focus={focus}
                  disabled={loading || from < 0}
                  onLoad={(d) => void load(d, from)}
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
  const [search, setSearch] = useState("")
  const [chosen, setChosen] = useState<"favorites" | "folder" | null>(null)
  const [path, setPath] = useState("")
  const root = useQuery({
    queryKey: ["media-folder", module, ""],
    queryFn: () => api.mediaFolder(module, ""),
  })
  const hasFolder = root.data?.configured === true
  const tab = chosen ?? (hasFolder ? "folder" : "favorites")
  const devices = decks.map((r) => of(r))
  const favorites = [
    ...new Set(devices.flatMap((d) => words(stateOf(d).favorites))),
  ].filter((f) => f.toLowerCase().includes(search.trim().toLowerCase()))
  const hasSpeaker = devices.map(
    (d) => words(stateOf(d).zone_speakers).length > 0
  )
  const tabButton = (id: "favorites" | "folder", label: string) => (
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
        {hasFolder ? (
          <>
            {tabButton("folder", t("Albums"))}
            {tabButton("favorites", t("Favoris Sonos"))}
          </>
        ) : (
          <span className="rounded-full bg-primary px-3 py-1 text-xs font-semibold text-primary-foreground">
            {t("Favoris Sonos")}
          </span>
        )}
        <input
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder={
            tab === "folder"
              ? t("Chercher dans ce dossier…")
              : t("Chercher un favori…")
          }
          className="h-9 w-64 max-w-full rounded-xl border bg-transparent px-3 text-sm"
        />
      </div>
      <LanAddress />
      {tab === "folder" && root.data?.problem ? (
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
        <div className="mt-3 grid gap-x-6 md:grid-cols-2">
          {favorites.map((f) => (
            <div
              key={f}
              draggable
              onDragStart={(e) => e.dataTransfer.setData(FAVORITE_TYPE, f)}
              className="flex cursor-grab items-center gap-3 border-t px-1.5 py-2 text-sm first:border-t-0 hover:bg-muted/50 md:[&:nth-child(2)]:border-t-0"
            >
              <span className="min-w-0 flex-1 truncate">{f}</span>
              <DeckButtons
                devices={devices}
                hasSpeaker={hasSpeaker}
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
      )}
    </div>
  )
}

/** The speakers of the home for the stage (`devices` of kind speaker, `style: "stage"`). */
export const speakersOf = (devices: DeviceView[] | undefined) =>
  (devices ?? []).filter((d) => deviceType(d).id === "speaker")
