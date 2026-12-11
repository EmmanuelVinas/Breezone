import { useState, type ReactNode } from "react"
import { Info, Power, Undo2 } from "lucide-react"
import type { DeviceAction, DeviceView } from "@/lib/api"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Slider } from "@/components/ui/slider"

/** The setting of a light (`light.set`), the action of a scene that may last a moment. */
export const isLightSet = (a: Pick<DeviceAction, "trait" | "action">) =>
  a.trait === "light" && a.action === "set"

/** The colours offered first, with their names (those of the pads of the ambience table). */
export const LIGHT_COLORS: [string, string][] = [
  ["#ff3b3b", t("rouge")],
  ["#ff8a1f", t("orange")],
  ["#ffd21f", t("jaune")],
  ["#35d96b", t("vert")],
  ["#22d3ee", t("cyan")],
  ["#3b82f6", t("bleu")],
  ["#a855f7", t("violet")],
  ["#ec4899", t("rose")],
]

/** The moments offered, in milliseconds. */
export const MOMENTS = [
  50, 100, 250, 500, 1_000, 2_000, 5_000, 30_000, 60_000, 600_000,
]

const MIN_MS = 50
const MAX_MS = 3_600_000
/** As the server: a light that does not tell its shortest moment holds a second. */
const DEFAULT_SHORTEST_MS = 1_000

type State = Record<string, unknown>

const stateOf = (d?: DeviceView) => (d?.state ?? {}) as State

/** The shortest moment a light holds (`flash_min_ms` of its state). */
export function shortestMs(d?: DeviceView) {
  const told = stateOf(d).flash_min_ms
  return Math.min(
    MAX_MS,
    Math.max(MIN_MS, typeof told === "number" ? told : DEFAULT_SHORTEST_MS)
  )
}

/** "50 ms", "1,5 s", "10 min", "1 h". */
export function momentLabel(ms: number) {
  if (ms < 1_000) return t("{n} ms", { n: ms })
  if (ms < 60_000)
    return t("{n} s", { n: (ms / 1_000).toLocaleString(undefined) })
  if (ms < 3_600_000)
    return t("{n} min", { n: Math.round((ms / 60_000) * 10) / 10 })
  return t("{n} h", { n: Math.round((ms / 3_600_000) * 10) / 10 })
}

const colorName = (hex: string) =>
  LIGHT_COLORS.find(([c]) => c === hex.toLowerCase())?.[1] ?? hex

/** "rouge 100 %, 50 ms, puis comme avant". */
export function describeLight(a: DeviceAction) {
  const p = a.params
  const parts: string[] = []
  if (p.on === false) parts.push(t("éteindre"))
  else {
    const look = [
      typeof p.color === "string"
        ? colorName(p.color)
        : typeof p.color_temp === "number"
          ? t("blanc {k} K", { k: p.color_temp })
          : t("allumer"),
      typeof p.brightness === "number" ? `${p.brightness} %` : "",
    ]
    parts.push(look.filter(Boolean).join(" "))
  }
  if (a.for_ms) {
    parts.push(momentLabel(a.for_ms))
    parts.push(a.then === "off" ? t("puis s'éteindre") : t("puis comme avant"))
  }
  return parts.join(", ")
}

function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: T
  options: [T, ReactNode][]
  onChange: (v: T) => void
  label: string
}) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="inline-flex overflow-hidden rounded-lg border"
    >
      {options.map(([v, l]) => (
        <button
          key={v}
          type="button"
          role="radio"
          aria-checked={value === v}
          onClick={() => onChange(v)}
          className={cn(
            "flex items-center gap-1.5 border-l px-3 py-1.5 text-sm first:border-l-0",
            value === v ? "bg-muted font-semibold" : "text-muted-foreground"
          )}
        >
          {l}
        </button>
      ))}
    </div>
  )
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <span className="w-20 text-sm font-medium">{label}</span>
      {children}
    </div>
  )
}

/** The whole setting of a light in a scene: on or off, its colour or white, its brightness, and
 * how long (for good, or a moment then back as it was or off). */
export function LightSetting({
  device,
  action,
  onChange,
}: {
  device?: DeviceView
  action: DeviceAction
  onChange: (a: DeviceAction) => void
}) {
  const state = stateOf(device)
  const p = action.params
  const off = p.on === false
  const colored = "color" in state
  const white = typeof state.color_temp === "number"
  const dimmable = "brightness" in state || colored || white
  const shortest = shortestMs(device)
  const [other, setOther] = useState(
    action.for_ms != null && !MOMENTS.includes(action.for_ms)
  )
  const params = (patch: Record<string, unknown>) => {
    const next = { ...p, ...patch }
    for (const [k, v] of Object.entries(next))
      if (v === undefined) delete next[k]
    onChange({ ...action, params: next })
  }
  const moment = (ms: number | null) =>
    onChange({
      ...action,
      for_ms: ms,
      then: ms == null ? null : (action.then ?? "restore"),
    })
  const firstMoment = MOMENTS.find((m) => m >= shortest) ?? shortest
  const tMin =
    typeof state.color_temp_min === "number" ? state.color_temp_min : 2000
  const tMax =
    typeof state.color_temp_max === "number" ? state.color_temp_max : 6500
  return (
    <div className="grid gap-3 rounded-xl border bg-background/40 p-3">
      <Row label={t("Action")}>
        <Segmented
          label={t("Action")}
          value={off ? "off" : "on"}
          onChange={(v) =>
            v === "off"
              ? onChange({
                  ...action,
                  params: { on: false },
                  then: action.for_ms ? "restore" : action.then,
                })
              : params({ on: true })
          }
          options={[
            ["on", t("Allumer")],
            ["off", t("Éteindre")],
          ]}
        />
      </Row>
      {!off && colored && (
        <Row label={t("Couleur")}>
          <div className="flex flex-wrap items-center gap-2">
            {LIGHT_COLORS.map(([c, name]) => {
              const on =
                typeof p.color === "string" && p.color.toLowerCase() === c
              return (
                <button
                  key={c}
                  type="button"
                  aria-label={name}
                  aria-pressed={on}
                  title={name}
                  onClick={() =>
                    params({
                      color: on ? undefined : c,
                      color_temp: undefined,
                      on: true,
                    })
                  }
                  className={cn(
                    "size-7 rounded-full border border-white/15",
                    on &&
                      "ring-2 ring-foreground ring-offset-2 ring-offset-background"
                  )}
                  style={{ background: c }}
                />
              )
            })}
            <label
              title={t("Autre couleur")}
              className="relative size-7 cursor-pointer overflow-hidden rounded-full border border-white/15 bg-[conic-gradient(#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00)]"
            >
              <span className="sr-only">{t("Autre couleur")}</span>
              <input
                type="color"
                value={typeof p.color === "string" ? p.color : "#ffffff"}
                onChange={(e) =>
                  params({
                    color: e.target.value,
                    color_temp: undefined,
                    on: true,
                  })
                }
                className="absolute inset-0 cursor-pointer opacity-0"
              />
            </label>
          </div>
        </Row>
      )}
      {!off && white && (
        <Row label={t("Blanc")}>
          <Slider
            className="max-w-72 flex-1"
            min={tMin}
            max={tMax}
            step={100}
            value={[typeof p.color_temp === "number" ? p.color_temp : tMin]}
            onValueChange={([k]) =>
              params({ color_temp: k, color: undefined, on: true })
            }
            aria-label={t("Température de blanc")}
          />
          <span className="w-16 text-sm text-muted-foreground">
            {typeof p.color_temp === "number"
              ? `${p.color_temp} K`
              : t("inchangé")}
          </span>
        </Row>
      )}
      {!off && dimmable && (
        <Row label={t("Intensité")}>
          <Slider
            className="max-w-72 flex-1"
            min={1}
            max={100}
            value={[typeof p.brightness === "number" ? p.brightness : 100]}
            onValueChange={([b]) => params({ brightness: b, on: true })}
            aria-label={t("Intensité")}
          />
          <span className="w-16 text-sm text-muted-foreground">
            {typeof p.brightness === "number"
              ? `${p.brightness} %`
              : t("inchangée")}
          </span>
        </Row>
      )}
      <Row label={t("Durée")}>
        <Segmented
          label={t("Durée")}
          value={action.for_ms ? "moment" : "always"}
          onChange={(v) => moment(v === "moment" ? firstMoment : null)}
          options={[
            ["moment", t("Un moment")],
            ["always", t("Sans fin")],
          ]}
        />
      </Row>
      {action.for_ms != null && (
        <>
          <div className="flex flex-wrap items-center gap-1.5">
            {MOMENTS.map((ms) => {
              const tooShort = ms < shortest
              const on = !other && action.for_ms === ms
              return (
                <button
                  key={ms}
                  type="button"
                  disabled={tooShort}
                  aria-pressed={on}
                  onClick={() => {
                    setOther(false)
                    moment(ms)
                  }}
                  className={cn(
                    "rounded-full border px-3 py-1 text-sm",
                    on &&
                      "border-transparent bg-primary font-semibold text-primary-foreground",
                    tooShort && "line-through opacity-40"
                  )}
                >
                  {momentLabel(ms)}
                </button>
              )
            })}
            <button
              type="button"
              aria-pressed={other}
              onClick={() => setOther(true)}
              className={cn(
                "rounded-full border border-dashed px-3 py-1 text-sm",
                other &&
                  "border-solid border-transparent bg-primary font-semibold text-primary-foreground"
              )}
            >
              {t("Autre…")}
            </button>
            {other && (
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="number"
                  min={shortest / 1_000}
                  max={MAX_MS / 1_000}
                  step={0.05}
                  value={action.for_ms / 1_000}
                  onChange={(e) => {
                    const s = Number(e.target.value)
                    if (Number.isFinite(s) && s > 0)
                      moment(
                        Math.min(
                          MAX_MS,
                          Math.max(shortest, Math.round(s * 1_000))
                        )
                      )
                  }}
                  className="h-8 w-24 rounded-md border bg-transparent px-2"
                  aria-label={t("Durée en secondes")}
                />
                {t("s")}
              </label>
            )}
          </div>
          {shortest > MIN_MS && (
            <p className="flex items-start gap-2 text-xs text-muted-foreground">
              <Info className="mt-0.5 size-3.5 shrink-0" aria-hidden />
              {t(
                "Cette lumière met environ {d} à réagir : elle ne sait pas faire plus court. Les lumières Hue, elles, descendent à 50 ms.",
                { d: momentLabel(shortest) }
              )}
            </p>
          )}
          <Row label={t("Ensuite")}>
            <Segmented
              label={t("Ensuite")}
              value={off ? "restore" : (action.then ?? "restore")}
              onChange={(then) => onChange({ ...action, then })}
              options={
                off
                  ? [
                      [
                        "restore",
                        <>
                          <Undo2 className="size-3.5" aria-hidden />
                          {t("Revenir comme avant")}
                        </>,
                      ],
                    ]
                  : [
                      [
                        "restore",
                        <>
                          <Undo2 className="size-3.5" aria-hidden />
                          {t("Revenir comme avant")}
                        </>,
                      ],
                      [
                        "off",
                        <>
                          <Power className="size-3.5" aria-hidden />
                          {t("Éteindre")}
                        </>,
                      ],
                    ]
              }
            />
          </Row>
        </>
      )}
    </div>
  )
}
