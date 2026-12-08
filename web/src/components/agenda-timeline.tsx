import { useEffect, useState } from "react"
import { Link } from "react-router"
import { useQuery } from "@tanstack/react-query"
import { Clock, Cloud, Hourglass, Sparkles, Sun } from "lucide-react"
import type { AgendaItem } from "@/lib/api"
import { api } from "@/lib/api"
import { agendaOf } from "@/lib/agenda"
import {
  useChosenInstallations,
  useGoesWithChosen,
} from "@/lib/selected-installation"
import { DeviceTypeIcon, TYPES } from "@/lib/device-icons"
import type { DeviceType } from "@/lib/device-icons"
import { clock } from "@/components/timers"
import { Card, CardContent } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { cn } from "@/lib/utils"
import { locale, t } from "@/lib/i18n"

type Span = "today" | "tomorrow" | "week"

const DAY = 86_400
/** The height of a row of a line (px), and the share of a line a label takes at most (%). */
const LANE = 36
const LABEL = 24

/** Where each thing of a line goes, so that no two labels overlap: its row, and how many rows. */
function lanesOf(items: AgendaItem[], from: number) {
  const ends: number[] = []
  const lanes = items.map((i) => {
    const left = pct(i.at, from)
    const [a, b] =
      i.until && i.until > i.at
        ? [left, pct(i.until, from)]
        : i.done && i.source === "automation"
          ? [left - 0.5, left + 0.5]
          : left > 100 - LABEL
            ? [left - LABEL, left]
            : [left, left + LABEL]
    let lane = ends.findIndex((end) => end <= a)
    if (lane < 0) lane = ends.length
    ends[lane] = b
    return lane
  })
  return { lanes, count: Math.max(1, ends.length) }
}

const HATCHED =
  "repeating-linear-gradient(135deg, color-mix(in oklch, var(--warning) 30%, transparent) 0 4px, transparent 4px 8px)"
const OTHER: DeviceType = TYPES[TYPES.length - 1]

/** "2026-12-08", local. */
function isoDay(d: Date) {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`
}

/** Where an item goes on a line of a day starting at `from` (0 to 100). */
function pct(ts: number, from: number) {
  return Math.min(100, Math.max(0, ((ts - from) / DAY) * 100))
}

function link(item: AgendaItem) {
  if (item.source === "automation")
    return `/programmations?automation=${item.id}`
  if (item.source === "timer") return "/routines"
  return "/programmations#airzone"
}

function ItemIcon({ item }: { item: AgendaItem }) {
  const cls = "size-3 shrink-0"
  if (item.source === "timer") return <Hourglass className={cls} />
  if (item.source === "airzone") return <Cloud className={cls} />
  if (item.scene) return <Sparkles className={cls} />
  if (item.trigger === "sun" || item.trigger === "facade")
    return <Sun className={cls} />
  return <Clock className={cls} />
}

function title(item: AgendaItem) {
  const when = item.until
    ? `${clock(item.at)} – ${clock(item.until)}`
    : clock(item.at)
  return `${item.name} · ${when}${item.done ? ` · ${t("déclenché")}` : ""}`
}

/** One thing on a line: a band for what lasts, a dot for what happened, a mark for what is planned. */
function Mark({
  item,
  from,
  labels,
  lane = 0,
}: {
  item: AgendaItem
  from: number
  labels: boolean
  /** The row of the line it goes on, when labels would overlap. */
  lane?: number
}) {
  const left = pct(item.at, from)
  const box = { top: lane * LANE + 4, height: LANE - 8 }
  const tone =
    item.source === "timer"
      ? "border-dashed border-warning text-warning"
      : item.source === "airzone"
        ? "border-heat/60 bg-heat/25"
        : item.scene
          ? "border-fan/60 bg-fan/25"
          : "border-primary/60 bg-primary/25"
  if (item.until && item.until > item.at) {
    const width = pct(item.until, from) - left
    const planned = !item.done
    return (
      <Link
        to={link(item)}
        title={title(item)}
        className={cn(
          "absolute flex items-center gap-1 overflow-hidden rounded-lg border px-2 text-xs whitespace-nowrap",
          planned && item.trigger === "facade"
            ? "border-dashed border-warning/70 bg-warning/10"
            : tone
        )}
        style={{
          ...box,
          left: `${left}%`,
          width: `${Math.max(width, 0.8)}%`,
          backgroundImage:
            planned && item.trigger === "facade" ? HATCHED : undefined,
        }}
      >
        {labels && (
          <>
            <ItemIcon item={item} />
            {item.name}
          </>
        )}
      </Link>
    )
  }
  if (item.done && item.source === "automation")
    return (
      <Link
        to={link(item)}
        title={title(item)}
        aria-label={title(item)}
        className="absolute size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-primary ring-3 ring-card"
        style={{ left: `${left}%`, top: lane * LANE + LANE / 2 }}
      />
    )
  if (!labels)
    return (
      <Link
        to={link(item)}
        title={title(item)}
        aria-label={title(item)}
        className={cn(
          "absolute inset-y-1.5 w-1.5 -translate-x-1/2 rounded-full border",
          tone
        )}
        style={{ left: `${left}%` }}
      />
    )
  return (
    <Link
      to={link(item)}
      title={title(item)}
      className={cn(
        "absolute flex items-center gap-1 rounded-lg border px-2 text-xs whitespace-nowrap",
        tone,
        left > 100 - LABEL ? "-translate-x-full" : ""
      )}
      style={{ ...box, left: `${left}%`, maxWidth: `${LABEL}%` }}
    >
      <ItemIcon item={item} />
      <span className="truncate">{item.name}</span>
    </Link>
  )
}

function Line({
  label,
  children,
  now,
  from,
  lanes = 1,
}: {
  label: React.ReactNode
  children: React.ReactNode
  now: number
  from: number
  lanes?: number
}) {
  const today = now >= from && now < from + DAY
  return (
    <div className="flex items-center gap-3">
      <div className="flex w-28 shrink-0 items-center gap-2 text-sm sm:w-36">
        {label}
      </div>
      <div
        className="relative flex-1 rounded-xl bg-muted/50"
        style={{ height: lanes * LANE }}
      >
        {today && (
          <div
            className="absolute inset-y-0 left-0 rounded-l-xl bg-black/15"
            style={{ width: `${pct(now, from)}%` }}
          />
        )}
        {children}
        {today && (
          <div
            className="absolute -inset-y-1 w-0.5 bg-foreground"
            style={{ left: `${pct(now, from)}%` }}
          />
        )}
      </div>
    </div>
  )
}

/** What is planned and what happened, today, tomorrow or this week, by type of device. */
export function AgendaTimeline() {
  const [span, setSpan] = useState<Span>("today")
  const [now, setNow] = useState(() => Date.now() / 1000)
  useEffect(() => {
    const tick = setInterval(() => setNow(Date.now() / 1000), 60_000)
    return () => clearInterval(tick)
  }, [])
  const start = new Date(now * 1000)
  if (span === "tomorrow") start.setDate(start.getDate() + 1)
  const date = isoDay(start)
  const days = span === "week" ? 7 : 1
  const agenda = useQuery({
    queryKey: ["agenda", date, days],
    queryFn: () => api.agenda(date, days),
    refetchInterval: 60_000,
  })
  const { chosen } = useChosenInstallations()
  const goes = useGoesWithChosen()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const shown = new Set((devices.data ?? []).filter(goes).map((d) => d.id))
  const data = devices.data ? agenda.data : undefined
  // Tomorrow and the week: only what is planned.
  const items = agendaOf(data?.items ?? [], chosen?.id, shown).filter(
    (i) => span === "today" || !i.done
  )

  let lines: React.ReactNode
  if (!data) lines = <Skeleton className="h-36 rounded-2xl" />
  else if (!items.length)
    lines = (
      <p className="rounded-2xl border border-dashed p-6 text-center text-sm text-muted-foreground">
        {t("Rien de prévu.")}
      </p>
    )
  else if (span === "week") {
    lines = Array.from({ length: 7 }, (_, d) => {
      const day = new Date(start)
      day.setDate(day.getDate() + d)
      day.setHours(0, 0, 0, 0)
      const from = day.getTime() / 1000
      return (
        <Line
          key={d}
          from={from}
          now={now}
          label={day.toLocaleDateString(locale(), {
            weekday: "short",
            day: "numeric",
          })}
        >
          {items
            .filter((i) => i.at >= from && i.at < from + DAY)
            .map((i) => (
              <Mark
                key={`${i.source}${i.id}${i.at}`}
                item={i}
                from={from}
                labels={false}
              />
            ))}
        </Line>
      )
    })
  } else {
    const types = TYPES.filter((ty) =>
      items.some((i) => i.types.includes(ty.id))
    )
    const others = items.filter(
      (i) => !i.types.some((x) => TYPES.some((ty) => ty.id === x))
    )
    const rows: [DeviceType, AgendaItem[]][] = types.map((ty) => [
      ty,
      items.filter((i) => i.types.includes(ty.id)),
    ])
    if (others.length) rows.push([OTHER, others])
    lines = rows.map(([ty, list]) => {
      const sorted = [...list].sort((a, b) => a.at - b.at)
      const { lanes, count } = lanesOf(sorted, data.from)
      return (
        <Line
          key={ty.id}
          from={data.from}
          now={now}
          lanes={count}
          label={
            <>
              <DeviceTypeIcon
                of={ty}
                className="size-4 text-muted-foreground"
              />
              <span className="truncate">{ty.label}</span>
            </>
          }
        >
          {sorted.map((i, n) => (
            <Mark
              key={`${i.source}${i.id}${i.at}`}
              item={i}
              from={data.from}
              labels
              lane={lanes[n]}
            />
          ))}
        </Line>
      )
    })
  }

  return (
    <Card className="rounded-3xl">
      <CardContent className="grid gap-3">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-lg font-semibold">
              {span === "today"
                ? t("Aujourd'hui")
                : span === "tomorrow"
                  ? t("Demain")
                  : t("Semaine")}
            </h2>
            <p className="text-sm text-muted-foreground">
              {t(
                "Ce qui est prévu et ce qui s'est déclenché, par type d'appareil"
              )}
            </p>
          </div>
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            value={span}
            onValueChange={(v) => v && setSpan(v as Span)}
            aria-label={t("Période")}
          >
            <ToggleGroupItem value="today">{t("Aujourd'hui")}</ToggleGroupItem>
            <ToggleGroupItem value="tomorrow">{t("Demain")}</ToggleGroupItem>
            <ToggleGroupItem value="week">{t("Semaine")}</ToggleGroupItem>
          </ToggleGroup>
        </div>
        {lines}
        {data && items.length > 0 && (
          <>
            <div className="flex items-center gap-3">
              <span className="w-28 shrink-0 sm:w-36" />
              <div className="flex flex-1 justify-between text-xs text-muted-foreground">
                {[0, 3, 6, 9, 12, 15, 18, 21, 24].map((h) => (
                  <span key={h}>{t("{h} h", { h })}</span>
                ))}
              </div>
            </div>
            <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground sm:pl-39">
              <span className="flex items-center gap-1.5">
                <span className="h-3 w-5 rounded border border-fan/60 bg-fan/25" />
                {t("à une heure ou au soleil")}
              </span>
              <span className="flex items-center gap-1.5">
                <span
                  className="h-3 w-5 rounded border border-dashed border-warning/70 bg-warning/10"
                  style={{ backgroundImage: HATCHED }}
                />
                {t("prévu (soleil sur une façade)")}
              </span>
              <span className="flex items-center gap-1.5">
                <span className="size-2.5 rounded-full bg-primary" />
                {t("déclenché (événement)")}
              </span>
              <span className="flex items-center gap-1.5">
                <span className="h-3 w-5 rounded border border-dashed border-warning" />
                {t("minuterie")}
              </span>
              <span className="flex items-center gap-1.5">
                <Cloud className="size-3" />
                {t("programmation Airzone")}
              </span>
            </div>
          </>
        )}
      </CardContent>
    </Card>
  )
}
