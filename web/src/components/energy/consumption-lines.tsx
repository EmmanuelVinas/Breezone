import { useQuery } from "@tanstack/react-query"
import {
  Area,
  CartesianGrid,
  ComposedChart,
  Line,
  ReferenceLine,
  XAxis,
  YAxis,
} from "recharts"
import { ChevronLeft, ChevronRight } from "lucide-react"
import { api, type EnergyLines } from "@/lib/api"
import { time, watts } from "@/lib/format"
import { locale, t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { useChosenInstallation } from "@/lib/selected-installation"
import {
  COLOR,
  CONSUMER_COLORS,
  PERIOD_DAYS,
  dayLabel,
  shiftDay,
  useHidden,
  type Period,
} from "@/components/energy/sections"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
} from "@/components/ui/chart"
import type { ChartConfig } from "@/components/ui/chart"
import { Skeleton } from "@/components/ui/skeleton"

const DAY = 86_400

/** A consumer the same from one period to the next, whatever its rank. */
const keyOf = (c: EnergyLines["consumers"][number]) =>
  `${c.name}-${c.device_id}-${c.room_id}`

function stepLabel(bucket: number) {
  if (bucket >= 7 * DAY)
    return t("Puissance moyenne de chaque ligne chaque semaine")
  if (bucket >= DAY) return t("Puissance moyenne de chaque ligne chaque jour")
  if (bucket > 900)
    return t("Puissance moyenne de chaque ligne toutes les 2 heures")
  return t("Puissance de chaque ligne toutes les 15 minutes")
}

/** The time of a point, as precise as its step. */
function pointLabel(ts: number, bucket: number) {
  if (bucket <= 900) return time(ts)
  const d = new Date(ts * 1000)
  if (bucket >= 7 * DAY)
    return t("Semaine du {day}", {
      day: d.toLocaleDateString(locale(), { day: "numeric", month: "short" }),
    })
  return d.toLocaleDateString(
    locale(),
    bucket >= DAY
      ? { weekday: "short", day: "numeric", month: "short" }
      : { weekday: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }
  )
}

function axisLabel(ts: number, bucket: number) {
  const d = new Date(ts * 1000)
  if (bucket <= 900) return time(ts)
  if (bucket >= DAY)
    return d.toLocaleDateString(locale(), { day: "numeric", month: "short" })
  return d.toLocaleDateString(locale(), { weekday: "short", day: "numeric" })
}

/**
 * The consumption of the home line by line: a curve per consumption measure (as in « En ce
 * moment », same colors), the rest of the home, and the home behind. A day by quarter of an hour;
 * a longer period by 2 hours up to a week, by day up to a month (four lines by 6 hours do not
 * read), by week beyond.
 */
export function ConsumptionLines({
  period,
  date,
  today,
  onDate,
}: {
  period: Period
  date: string
  today: string
  onDate?: (d: string) => void
}) {
  const installation = useChosenInstallation()?.id
  const { hidden, toggle } = useHidden([])
  const days = Math.min(PERIOD_DAYS[period], 366)
  const daily = period === "month" ? DAY : undefined
  const day = useQuery({
    // The same as the curve of the day: one request for both.
    queryKey: ["energy-day", date, installation],
    queryFn: () => api.energyDay(date, installation),
    enabled: period === "day",
    refetchInterval: date === today ? 60_000 : false,
  })
  const range = useQuery({
    queryKey: daily ? ["energy-period", days, daily] : ["energy-period", days],
    queryFn: () => api.energyPeriod(days, undefined, daily),
    enabled: period !== "day",
    refetchInterval: 5 * 60_000,
  })
  const data = period === "day" ? day.data : range.data
  const loading = period === "day" ? day.isLoading : range.isLoading
  const bucket = data?.bucket ?? 900
  const lines = data?.lines
  const consumers = lines?.consumers ?? []
  const withOther =
    consumers.length > 0 && !!lines?.other.some((v) => v != null)
  const kw = (v: number | null | undefined) => (v == null ? null : v / 1000)
  const rows = (data?.points ?? []).map((p, i) => {
    const row: Record<string, number | null> = { ts: p.ts, home: kw(p.home) }
    consumers.forEach((c, j) => (row[`c${j}`] = kw(c.power[i])))
    if (withOther) row.other = kw(lines?.other[i])
    return row
  })
  const config: ChartConfig = {
    home: { label: t("Consommation de la maison"), color: COLOR.home },
    ...Object.fromEntries(
      consumers.map((c, j) => [
        `c${j}`,
        { label: c.name, color: CONSUMER_COLORS[j % CONSUMER_COLORS.length] },
      ])
    ),
    other: { label: t("Autres usages"), color: COLOR.other },
  }
  const chips = [
    ...consumers.map((c, j) => ({ key: keyOf(c), dataKey: `c${j}` })),
    ...(withOther ? [{ key: "other", dataKey: "other" }] : []),
  ]
  const now = day.dataUpdatedAt / 1000
  const from = rows[0]?.ts ?? 0
  const until = period === "day" ? from + bucket * rows.length : undefined
  const isToday = period === "day" && date === today
  const description =
    period === "day" && !isToday
      ? dayLabel(date, "long")
      : period === "week"
        ? `${t("7 derniers jours")} · ${stepLabel(bucket)}`
        : period === "month"
          ? `${t("30 derniers jours")} · ${stepLabel(bucket)}`
          : period === "day"
            ? stepLabel(bucket)
            : `${t("12 derniers mois")} · ${stepLabel(bucket)}`

  return (
    <Card className="h-full rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle>{t("Consommation par ligne")}</CardTitle>
          <CardDescription className="first-letter:uppercase">
            {description}
          </CardDescription>
        </div>
        {period === "day" && onDate && (
          <div className="flex items-center gap-1">
            <Button
              variant="outline"
              size="icon"
              aria-label={t("Jour précédent")}
              onClick={() => onDate(shiftDay(date, -1))}
            >
              <ChevronLeft />
            </Button>
            <Button
              variant="outline"
              size="icon"
              aria-label={t("Jour suivant")}
              disabled={date >= today}
              onClick={() => onDate(shiftDay(date, 1))}
            >
              <ChevronRight />
            </Button>
          </div>
        )}
      </CardHeader>
      <CardContent className="space-y-3">
        {loading ? (
          <Skeleton className="h-72 w-full" />
        ) : consumers.length === 0 ? (
          <div className="flex h-72 items-center justify-center text-center text-sm text-muted-foreground">
            {period === "day" && day.data?.source === "linky"
              ? t(
                  "Ce jour a été relevé par Linky : il n'a que le total de la maison."
                )
              : t(
                  "Pas de mesure de consommation : donnez le rôle « Consommation » à une prise ou une pince qui mesure."
                )}
          </div>
        ) : (
          <>
            <div className="flex flex-wrap gap-2">
              {chips.map(({ key, dataKey }) => (
                <button
                  key={key}
                  type="button"
                  onClick={() => toggle(key)}
                  aria-pressed={!hidden.has(key)}
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs transition-opacity",
                    hidden.has(key) && "opacity-40"
                  )}
                >
                  <span
                    className="size-2.5 rounded-sm"
                    style={{ background: config[dataKey].color }}
                  />
                  {config[dataKey].label}
                </button>
              ))}
              <span className="inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs">
                <span
                  className="size-2.5 rounded-sm opacity-40"
                  style={{ background: COLOR.home }}
                />
                {t("Consommation de la maison")}
              </span>
            </div>
            <ChartContainer config={config} className="aspect-auto h-72 w-full">
              <ComposedChart data={rows} margin={{ left: 0, right: 8 }}>
                <CartesianGrid vertical={false} />
                <XAxis
                  dataKey="ts"
                  type="number"
                  domain={until ? [from, until] : ["dataMin", "dataMax"]}
                  scale="time"
                  tickFormatter={(ts: number) => axisLabel(ts, bucket)}
                  tickLine={false}
                  axisLine={false}
                  minTickGap={48}
                />
                <YAxis
                  tickLine={false}
                  axisLine={false}
                  width={68}
                  tickFormatter={(v: number) => watts(v * 1000)}
                />
                {isToday && until && now > from && now < until && (
                  <ReferenceLine
                    x={now}
                    stroke="var(--muted-foreground)"
                    strokeDasharray="3 3"
                    label={{
                      value: t("maintenant"),
                      position: "insideTopRight",
                      fill: "var(--muted-foreground)",
                      fontSize: 11,
                    }}
                  />
                )}
                <ChartTooltip
                  isAnimationActive={false}
                  content={
                    <ChartTooltipContent
                      labelFormatter={(_, p) =>
                        p?.[0]
                          ? pointLabel(Number(p[0].payload.ts), bucket)
                          : ""
                      }
                      formatter={(value, name, item) => (
                        <div className="flex w-full items-center justify-between gap-4">
                          <span className="flex items-center gap-1.5 text-muted-foreground">
                            <span
                              className="size-2 rounded-[2px]"
                              style={{ background: item.color }}
                            />
                            {config[String(name)]?.label}
                          </span>
                          <span className="tabular font-medium">
                            {watts(Number(value) * 1000)}
                          </span>
                        </div>
                      )}
                    />
                  }
                />
                <Area
                  dataKey="home"
                  type="monotone"
                  stroke="none"
                  fill="var(--color-home)"
                  fillOpacity={0.08}
                  connectNulls={false}
                  isAnimationActive={false}
                />
                {chips.map(({ key, dataKey }) => (
                  <Line
                    key={key}
                    dataKey={dataKey}
                    type="monotone"
                    stroke={`var(--color-${dataKey})`}
                    strokeWidth={2}
                    dot={false}
                    connectNulls={false}
                    hide={hidden.has(key)}
                    isAnimationActive={false}
                  />
                ))}
              </ComposedChart>
            </ChartContainer>
          </>
        )}
      </CardContent>
    </Card>
  )
}
