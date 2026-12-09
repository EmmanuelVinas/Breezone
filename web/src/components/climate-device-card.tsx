import { useEffect, useRef, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { Flame, Minus, Plus, Power } from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import { brand } from "@/lib/brands"
import { MODE_TONE, errorText, formatTemp, stateNumber } from "@/lib/format"
import { cn } from "@/lib/utils"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Switch } from "@/components/ui/switch"
import { Sparkline } from "@/components/sparkline"
import { locale, t } from "@/lib/i18n"

/** Modules whose devices are not switched on or off from Breezone (yet): their state shows as a badge. */
const NO_TOGGLE = new Set(["hoben"])

/** The title of the devices of a module on the page (« Poêles »), its brand otherwise. */
export function climateGroupName(source: string) {
  return source === "hoben" ? t("Poêles") : brand(source)
}

/** What a sensor of the same source shows ("Combustion", "60 %"). */
function sensorValue(d: DeviceView) {
  const s = d.state ?? {}
  if (typeof s.text === "string" && s.text) return s.text
  const v = stateNumber(d, "value")
  if (v === null) return null
  const unit = typeof s.unit === "string" ? s.unit : ""
  return `${v.toLocaleString(locale(), { maximumFractionDigits: 1 })}${unit ? ` ${unit}` : ""}`
}

/**
 * A heating or cooling device of a module (a pellet stove) on the Confort thermique page: the
 * card of a zone, with the readings of the other devices of its source under it.
 */
export function ClimateDeviceCard({
  device,
  sensors,
}: {
  device: DeviceView
  /** The other devices of its source (state, power, smoke…). */
  sensors: DeviceView[]
}) {
  const qc = useQueryClient()
  const s = device.state ?? {}
  const on = s.on === true
  const demand = s.demand === true
  const setpoint = stateNumber(device, "setpoint")
  const tone = on
    ? s.mode === "cooling"
      ? MODE_TONE.cooling
      : MODE_TONE.heating
    : MODE_TONE.stop
  const canDrive = device.can_control && device.available
  const toggle = !NO_TOGGLE.has(device.source)
  const history = useQuery({
    queryKey: ["device-history", device.id, 24],
    queryFn: () => api.deviceHistory(device.id, 24, 96),
    refetchInterval: 5 * 60_000,
  })
  const trend = history.data?.series.room_temp ?? []
  const act = useMutation({
    mutationFn: (params: Record<string, unknown>) =>
      api.act(device.id, "climate.zone", "set", params),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })

  // Quick +/- taps make a single command, as on a zone.
  const [draft, setDraft] = useState<number | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [])
  const value = draft ?? setpoint ?? 20
  const nudge = (delta: number) => {
    const next = Math.min(30, Math.max(5, Math.round((value + delta) * 2) / 2))
    setDraft(next)
    clearTimeout(timer.current)
    timer.current = setTimeout(() => {
      if (next === setpoint) return setDraft(null)
      act.mutate(
        { setpoint: next },
        { onSettled: () => setDraft((d) => (d === next ? null : d)) }
      )
    }, 700)
  }

  const readings = sensors
    .map((x) => ({ id: x.id, name: x.name, value: sensorValue(x) }))
    .filter((x) => x.value !== null)

  return (
    <div
      className={cn(
        "relative h-full overflow-hidden rounded-3xl border bg-card p-5 transition-all",
        on && "shadow-xl ring-1",
        on && tone.ring
      )}
    >
      {on && (
        <div
          className={cn(
            "pointer-events-none absolute -top-16 -right-16 size-48 rounded-full blur-3xl",
            tone.bg
          )}
        />
      )}
      <div className="relative flex items-start justify-between gap-3">
        <div className="min-w-0">
          <h3 className="truncate text-base font-semibold">{device.name}</h3>
          <div className="mt-0.5 flex items-center gap-1.5 text-xs text-muted-foreground">
            {!device.available ? (
              <span>{t("indisponible")}</span>
            ) : on ? (
              <span
                className={cn(
                  "inline-flex items-center gap-1 font-medium",
                  tone.text
                )}
              >
                <Flame className={cn("size-3.5", demand && "animate-pulse")} />
                {demand ? t("En demande") : t("Allumé")}
              </span>
            ) : (
              <span>{t("Éteint")}</span>
            )}
          </div>
        </div>
        {toggle ? (
          <Switch
            checked={on}
            disabled={!canDrive}
            loading={act.isPending}
            onCheckedChange={(v) => act.mutate({ on: v })}
            aria-label={on ? t("Éteindre") : t("Allumer")}
          />
        ) : (
          <Badge
            variant="secondary"
            className="gap-1"
            title={t(
              "La marche et l'arrêt se font dans l'application du fabricant."
            )}
          >
            <Power className="size-3" /> {on ? t("Allumé") : t("Éteint")}
          </Badge>
        )}
      </div>

      {trend.length > 1 && (
        <Sparkline
          points={trend}
          format={(v) => formatTemp(v)}
          className={cn(
            "relative mt-4 h-9 w-full",
            on ? tone.text : "text-muted-foreground/70"
          )}
          label={t("Température sur 24 h : de {min} à {max}", {
            min: formatTemp(Math.min(...trend.map((p) => p[1]))),
            max: formatTemp(Math.max(...trend.map((p) => p[1]))),
          })}
        />
      )}

      <div
        className={cn(
          "relative flex items-end justify-between gap-3",
          trend.length > 1 ? "mt-3" : "mt-5"
        )}
      >
        <div className="tabular text-5xl leading-none font-semibold tracking-tight">
          {formatTemp(stateNumber(device, "room_temp"))}
        </div>
        {setpoint !== null && (
          <div
            className={cn(
              "flex items-center gap-1 rounded-2xl bg-muted/60 p-1",
              !on && "opacity-60"
            )}
          >
            <Button
              size="icon"
              variant="ghost"
              className="size-8 rounded-xl"
              disabled={!canDrive}
              onClick={() => nudge(-0.5)}
              aria-label={t("Baisser")}
            >
              <Minus />
            </Button>
            <span
              className={cn(
                "tabular w-14 text-center text-lg font-semibold",
                draft !== null && tone.text
              )}
            >
              {formatTemp(value)}
            </span>
            <Button
              size="icon"
              variant="ghost"
              className="size-8 rounded-xl"
              disabled={!canDrive}
              onClick={() => nudge(0.5)}
              aria-label={t("Monter")}
            >
              <Plus />
            </Button>
          </div>
        )}
      </div>

      {readings.length > 0 && (
        <dl className="relative mt-4 grid grid-cols-2 gap-x-4 gap-y-1 border-t border-border/60 pt-3 text-xs">
          {readings.map((r) => (
            <div key={r.id} className="flex min-w-0 justify-between gap-2">
              <dt className="truncate text-muted-foreground">{r.name}</dt>
              <dd className="tabular shrink-0 font-medium">{r.value}</dd>
            </div>
          ))}
        </dl>
      )}
    </div>
  )
}
