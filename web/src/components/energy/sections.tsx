// The parts of the energy page, each a block of a dashboard (the energy page, the overview).
import { useAllRooms } from "@/lib/selected-installation"
import { BRAND } from "@/lib/brands"
import {
  Fragment,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  Area,
  Bar,
  CartesianGrid,
  Cell,
  ComposedChart,
  Line,
  Pie,
  PieChart,
  ReferenceLine,
  XAxis,
  YAxis,
} from "recharts"
import {
  BatteryCharging,
  ChevronLeft,
  ChevronRight,
  Clock,
  Home,
  Euro,
  Leaf,
  PiggyBank,
  Scale,
  Gauge,
  Plug,
  ShieldCheck,
  Sun,
  UtilityPole,
  Zap,
} from "lucide-react"
import type { LucideIcon } from "lucide-react"
import type { DayEnergy, DeviceView, EnergyLive, MeasureRole } from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import { kwh, number, percent, time, watts } from "@/lib/format"
import { inverterCounting, isInverter } from "@/lib/solar"
import { locale, t, tn } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Sparkline } from "@/components/sparkline"
import { useTariff } from "@/components/electricity/hooks"
import { useChosenInstallation } from "@/lib/selected-installation"
import { money } from "@/components/electricity/model"
import { Badge } from "@/components/ui/badge"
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
import { Switch } from "@/components/ui/switch"

export type Period = "day" | "week" | "month" | "year" | "years"

export const PERIOD_DAYS: Record<Period, number> = {
  day: 1,
  week: 7,
  month: 30,
  year: 365,
  years: 5 * 365 + 1,
}

/** Products providing the measures, as named in the page header. */
export const DRIVER_LABEL: Record<string, string> = BRAND

/** Downloads rows as a CSV file (separator `;`, read by spreadsheets in every language). */
export function downloadCsv(name: string, rows: (string | number | null)[][]) {
  const text = rows
    .map((r) => r.map((v) => (v === null ? "" : String(v))).join(";"))
    .join("\n")
  const url = URL.createObjectURL(new Blob([text], { type: "text/csv" }))
  const a = document.createElement("a")
  a.href = url
  a.download = name
  a.click()
  URL.revokeObjectURL(url)
}

export const COLOR = {
  solar: "var(--warning)",
  home: "var(--foreground)",
  grid: "var(--cool)",
  battery: "var(--success)",
  other: "var(--muted-foreground)",
  linky: "var(--dry)",
}

/** The series of a chart hidden by a click on its legend; Linky's starts hidden. */
export function useHidden(initial: string[] = ["linky"]) {
  const [hidden, setHidden] = useState<Set<string>>(() => new Set(initial))
  const toggle = (key: string) =>
    setHidden((h) => {
      const next = new Set(h)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  return { hidden, toggle }
}

/** Colors of the consumers in the breakdown. */
export const CONSUMER_COLORS = [
  "var(--chart-1)",
  "var(--chart-2)",
  "var(--chart-3)",
  "var(--chart-4)",
  "var(--primary)",
  "var(--heat)",
]

const ROLE_LABEL: Record<MeasureRole, string> = {
  grid: t("Réseau (toute la maison)"),
  grid_backup: t("Réseau, en relève"),
  solar: t("Production solaire"),
  battery: t("Batterie"),
  consumption: t("Consommation"),
}

export function isoDay(d: Date) {
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}

export function shiftDay(day: string, by: number) {
  const d = new Date(`${day}T12:00:00`)
  d.setDate(d.getDate() + by)
  return isoDay(d)
}

export function dayLabel(day: string, style: "long" | "short") {
  return new Date(`${day}T12:00:00`).toLocaleDateString(
    locale(),
    style === "long"
      ? { weekday: "long", day: "numeric", month: "long" }
      : { day: "2-digit", month: "2-digit" }
  )
}

function sum(values: (number | null)[]) {
  const present = values.filter((v): v is number => v !== null)
  return present.length ? present.reduce((a, b) => a + b, 0) : null
}

/** The energy of several days added up (the breakdown merges each consumer). */
export function total(days: DayEnergy[]): DayEnergy {
  const field = (k: keyof DayEnergy) =>
    sum(days.map((d) => d[k] as number | null))
  const consumers: DayEnergy["consumers"] = []
  for (const c of days.flatMap((d) => d.consumers)) {
    const same = consumers.find(
      (x) =>
        x.name === c.name &&
        x.device_id === c.device_id &&
        x.room_id === c.room_id
    )
    if (same) same.energy += c.energy
    else consumers.push({ ...c })
  }
  consumers.sort((a, b) => b.energy - a.energy)
  const devices: DayEnergy["devices"] = []
  for (const d of days.flatMap((x) => x.devices)) {
    const same = devices.find((x) => x.device_id === d.device_id)
    if (same) {
      same.energy_in += d.energy_in
      same.energy_out += d.energy_out
    } else devices.push({ ...d })
  }
  const costs = days.flatMap((d) => (d.cost ? [d.cost] : []))
  const add = (k: "energy" | "subscription" | "saved" | "earned") =>
    costs.reduce((a, c) => a + c[k], 0)
  return {
    cost: costs.length
      ? {
          energy: add("energy"),
          subscription: add("subscription"),
          saved: add("saved"),
          earned: add("earned"),
          days: costs.length,
        }
      : null,
    day: days[days.length - 1]?.day ?? "",
    imported: field("imported"),
    exported: field("exported"),
    production: field("production"),
    charged: field("charged"),
    discharged: field("discharged"),
    consumption: field("consumption"),
    self_consumed: field("self_consumed"),
    other: field("other"),
    consumers,
    devices,
  }
}

function ratio(a: number | null, b: number | null) {
  return a === null || b === null || b <= 0
    ? null
    : Math.min(1, Math.max(0, a / b))
}

function Kpi({
  icon: Icon,
  label,
  value,
  sub,
  color,
  curve,
}: {
  icon: LucideIcon
  label: string
  value: ReactNode
  sub?: ReactNode
  color: string
  /** Values along the period, drawn at the bottom of the tile. */
  curve?: KpiCurve
}) {
  return (
    <Card className="gap-2 rounded-3xl py-4">
      <CardContent className="flex h-full flex-col gap-1 px-4">
        <div
          className="flex items-center gap-1.5 text-xs font-medium"
          style={{ color }}
        >
          <Icon className="size-3.5" />
          {label}
        </div>
        <div className="tabular font-heading text-2xl font-semibold">
          {value}
        </div>
        {sub && <div className="text-xs text-muted-foreground">{sub}</div>}
        {curve && curve.points.length > 1 && (
          <div className="mt-auto pt-1" style={{ color }}>
            <Sparkline
              points={curve.points}
              format={curve.format}
              at={curve.at}
              className="h-10"
              label={label}
            />
          </div>
        )}
      </CardContent>
    </Card>
  )
}

/** What the tiles may draw: each flow along the period (per quarter of an hour, or per day). */
/** A curve of a figure along the period: `[ts, value]` points, how a value and a time read. */
export type KpiCurve = {
  points: [number, number][]
  format: (v: number) => string
  at?: (ts: number) => string
}

export type KpiCurves = Partial<
  Record<"production" | "consumption" | "grid" | "cost", KpiCurve>
>

/** The figures of the period, each of which a block may show alone. */
export const KPI_IDS = [
  "production",
  "consumption",
  "grid",
  "self",
  "autonomy",
  "cost",
  "gains",
  "balance",
  "shares",
  "battery",
] as const
export type KpiId = (typeof KPI_IDS)[number]

/** The figures shown when none is chosen: the balance repeats the cost and the gains, so only on request. */
export const DEFAULT_KPIS: KpiId[] = KPI_IDS.filter(
  (k) => k !== "balance" && k !== "shares"
)

export const KPI_LABEL: Record<KpiId, string> = {
  production: t("Production"),
  consumption: t("Consommation"),
  grid: t("Réseau électrique"),
  self: t("Autoconsommation"),
  autonomy: t("Autonomie"),
  cost: t("Coût"),
  gains: t("Gagné grâce au solaire"),
  balance: t("Coût réseau / gain solaire"),
  shares: t("Autoconsommation / autonomie"),
  battery: t("Batterie"),
}

export function Kpis({
  totals,
  live,
  showMoney = true,
  curves,
  only,
  linky,
}: {
  totals: DayEnergy
  live: EnergyLive
  /** The cost and the gains, and the euros under the energy (with a tariff). */
  showMoney?: boolean
  /** A curve at the bottom of the tiles (none: no curve). */
  curves?: KpiCurves
  /** The figures shown (none: all those the home has). */
  only?: KpiId[]
  /** The days of the period that came from Linky, and how far the grid measure is from it. */
  linky?: { days: number; gap: number | null }
}) {
  const { roles } = live
  const contract = useTariff()
  const currency = contract.data?.contract?.currency ?? "EUR"
  const cost = showMoney ? totals.cost : null
  const euros = (v: number) => money(v, currency, 2)
  const selfShare = ratio(totals.self_consumed, totals.production)
  const autonomy =
    roles.grid && (roles.solar || roles.battery)
      ? ratio(
          totals.consumption === null || totals.imported === null
            ? null
            : totals.consumption - totals.imported,
          totals.consumption
        )
      : null
  // Each figure the home has, then shown in the order chosen (the usual one otherwise).
  const tiles: Record<KpiId, ReactNode> = {
    production: roles.solar && (
      <Kpi
        icon={Sun}
        label={t("Production")}
        value={kwh(totals.production)}
        sub={
          cost
            ? t("vaut {price}", { price: euros(cost.saved + cost.earned) })
            : undefined
        }
        color={COLOR.solar}
        curve={curves?.production}
      />
    ),
    consumption: (
      <Kpi
        icon={Home}
        label={t("Consommation")}
        value={kwh(totals.consumption)}
        sub={[
          roles.solar && totals.self_consumed !== null
            ? t("dont {kwh} solaires", { kwh: kwh(totals.self_consumed) })
            : null,
          cost
            ? t("vaut {price}", { price: euros(cost.energy + cost.saved) })
            : null,
        ]
          .filter(Boolean)
          .join(" · ")}
        color={COLOR.home}
        curve={curves?.consumption}
      />
    ),
    grid: roles.grid && (
      <Kpi
        icon={UtilityPole}
        label={t("Réseau électrique")}
        value={kwh(totals.imported)}
        sub={[
          totals.exported
            ? t("{kwh} injectés", { kwh: kwh(totals.exported) })
            : t("tirés du réseau"),
          cost ? t("achetés {price}", { price: euros(cost.energy) }) : null,
          linky?.days
            ? tn(
                linky.days,
                "dont {n} jour relevé par Linky",
                "dont {n} jours relevés par Linky"
              )
            : null,
          linky?.gap != null
            ? t("écart avec Linky {gap}", {
                gap: `${linky.gap >= 0 ? "+" : ""}${number(linky.gap, 1)} %`,
              })
            : null,
        ]
          .filter(Boolean)
          .join(" · ")}
        color={COLOR.grid}
        curve={curves?.grid}
      />
    ),
    self: roles.solar && selfShare !== null && (
      <Kpi
        icon={Leaf}
        label={t("Autoconsommation")}
        value={percent(selfShare)}
        sub={t("de la production utilisée sur place")}
        color="var(--primary)"
      />
    ),
    autonomy: autonomy !== null && (
      <Kpi
        icon={ShieldCheck}
        label={t("Autonomie")}
        value={percent(autonomy)}
        sub={t("de la consommation couverte")}
        color={COLOR.battery}
      />
    ),
    cost: cost && (
      <Kpi
        icon={Euro}
        label={t("Coût")}
        value={euros(cost.energy + cost.subscription)}
        sub={[
          cost.days && cost.days > 1
            ? tn(cost.days, "sur {n} jour", "sur {n} jours")
            : null,
          t("dont {price} d'abonnement", { price: euros(cost.subscription) }),
        ]
          .filter(Boolean)
          .join(" · ")}
        color={COLOR.grid}
        curve={curves?.cost && { ...curves.cost, format: euros }}
      />
    ),
    gains: cost && roles.solar && (
      <Kpi
        icon={PiggyBank}
        label={t("Gagné grâce au solaire")}
        value={euros(cost.saved + cost.earned)}
        sub={
          cost.earned > 0
            ? t("{saved} économisés · {earned} de revente", {
                saved: euros(cost.saved),
                earned: euros(cost.earned),
              })
            : t("électricité non achetée")
        }
        color={COLOR.solar}
      />
    ),
    // What the grid cost against what the solar brought, side by side.
    balance: cost && roles.solar && (
      <Kpi
        icon={Scale}
        label={t("Coût réseau / gain solaire")}
        value={
          <>
            <span style={{ color: COLOR.grid }}>{euros(cost.energy)}</span>
            <span className="text-muted-foreground"> / </span>
            <span style={{ color: COLOR.solar }}>
              {euros(cost.saved + cost.earned)}
            </span>
          </>
        }
        sub={t("achetés au réseau / économisés ou revendus")}
        color="var(--foreground)"
      />
    ),
    // How much of the solar is used here, against how much of the home it covers.
    shares: roles.solar && (selfShare !== null || autonomy !== null) && (
      <Kpi
        icon={Gauge}
        label={t("Autoconsommation / autonomie")}
        value={
          <>
            <span style={{ color: "var(--primary)" }}>
              {selfShare === null ? "–" : percent(selfShare)}
            </span>
            <span className="text-muted-foreground"> / </span>
            <span style={{ color: COLOR.battery }}>
              {autonomy === null ? "–" : percent(autonomy)}
            </span>
          </>
        }
        sub={t(
          "de la production utilisée sur place / de la consommation couverte"
        )}
        color="var(--foreground)"
      />
    ),
    battery: roles.battery && (
      <Kpi
        icon={BatteryCharging}
        label={t("Batterie")}
        value={kwh(totals.discharged)}
        sub={t("restitués · {kwh} chargés", { kwh: kwh(totals.charged) })}
        color={COLOR.battery}
      />
    ),
  }
  return (
    <div
      className={
        only?.length === 1
          ? "grid h-full"
          : "grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5"
      }
    >
      {(only?.length ? only : DEFAULT_KPIS).map((id) =>
        tiles[id] ? <Fragment key={id}>{tiles[id]}</Fragment> : null
      )}
    </div>
  )
}

/** A link of the flow diagram; the dots move toward where the energy goes. */
/** What flows between a box of the card and the home. */
type Flow = {
  key: string
  power: number | null
  /** Where the energy goes on screen. */
  toward: "left" | "right"
  color: string
}

/**
 * The curves from each box to the home, drawn over the card once its boxes are laid out: each
 * leaves the middle of its box and lands on the ring, spread so that they do not meet in one point.
 * Drawn left to right, so that the dots go forward when the energy goes right.
 */
function useFlowCurves(box: React.RefObject<HTMLDivElement | null>) {
  const [paths, setPaths] = useState<Record<string, string>>({})
  useLayoutEffect(() => {
    const el = box.current
    if (!el) return
    const measure = () => {
      const hub = el.querySelector<HTMLElement>("[data-flow-hub]")
      const nodes = [...el.querySelectorAll<HTMLElement>("[data-flow-node]")]
      const b = el.getBoundingClientRect()
      const h = hub?.getBoundingClientRect()
      const next: Record<string, string> = {}
      // Stacked in one column (narrow screens): no curves.
      if (
        h &&
        nodes.every(
          (n) =>
            n.getBoundingClientRect().right <= h.left ||
            n.getBoundingClientRect().left >= h.right
        )
      ) {
        const cx = h.left + h.width / 2 - b.left
        const cy = h.top + h.height / 2 - b.top
        const r = h.width / 2
        for (const side of ["left", "right"]) {
          const same = nodes.filter((n) => n.dataset.side === side)
          same.forEach((n, i) => {
            const rect = n.getBoundingClientRect()
            const y = rect.top + rect.height / 2 - b.top
            const spread =
              same.length > 1 ? (i / (same.length - 1) - 0.5) * r * 0.5 : 0
            const reach = Math.sqrt(r * r - spread * spread)
            const ey = cy + spread
            const f = (v: number) => v.toFixed(1)
            if (side === "left") {
              const sx = rect.right - b.left
              const ex = cx - reach
              const mx = (sx + ex) / 2
              next[n.dataset.flowNode!] =
                `M${f(sx)},${f(y)} C${f(mx)},${f(y)} ${f(mx)},${f(ey)} ${f(ex)},${f(ey)}`
            } else {
              const sx = cx + reach
              const ex = rect.left - b.left
              const mx = (sx + ex) / 2
              next[n.dataset.flowNode!] =
                `M${f(sx)},${f(ey)} C${f(mx)},${f(ey)} ${f(mx)},${f(y)} ${f(ex)},${f(y)}`
            }
          })
        }
      }
      setPaths((was) =>
        JSON.stringify(was) === JSON.stringify(next) ? was : next
      )
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    return () => observer.disconnect()
  })
  return paths
}

function FlowCurves({
  flows,
  paths,
}: {
  flows: Flow[]
  paths: Record<string, string>
}) {
  return (
    <svg
      aria-hidden
      className="pointer-events-none absolute inset-0 size-full overflow-visible"
    >
      {flows.map((f) =>
        paths[f.key] ? (
          <path
            key={f.key}
            d={paths[f.key]}
            className="fz-curve"
            data-reverse={f.toward === "left" ? "" : undefined}
            data-idle={
              f.power === null || Math.abs(f.power) < 5 ? "" : undefined
            }
            stroke={f.color}
          />
        ) : null
      )}
    </svg>
  )
}

function FlowNode({
  icon: Icon,
  label,
  value,
  sub,
  to,
  color,
}: {
  icon: LucideIcon
  label: string
  value: string
  sub?: string
  /** The page that details it. */
  to?: string
  color: string
}) {
  return (
    <div
      className="w-full rounded-2xl border px-3.5 py-3 md:w-48"
      style={{
        background: `color-mix(in oklch, ${color} 10%, var(--card))`,
        borderColor: `color-mix(in oklch, ${color} 35%, transparent)`,
      }}
    >
      <div
        className="flex items-center gap-1.5 text-xs font-medium"
        style={{ color }}
      >
        <Icon className="size-3.5" />
        <span className="truncate">{label}</span>
      </div>
      <div className="tabular font-heading text-xl font-semibold">{value}</div>
      {sub && (
        <div className="truncate text-xs text-muted-foreground">
          {to ? (
            <Link to={to} className="hover:text-foreground hover:underline">
              {sub} ›
            </Link>
          ) : (
            sub
          )}
        </div>
      )}
    </div>
  )
}

export function FlowCard({
  live,
  solarSub,
}: {
  live: EnergyLive
  solarSub?: string
}) {
  const { roles } = live
  const box = useRef<HTMLDivElement>(null)
  const paths = useFlowCurves(box)
  const flows: Flow[] = []
  const sources: ReactNode[] = []
  if (roles.solar) {
    flows.push({
      key: "solar",
      power: live.solar,
      toward: "right",
      color: COLOR.solar,
    })
    sources.push(
      <FlowNode
        key="solar"
        icon={Sun}
        label={t("Solaire")}
        value={watts(live.solar)}
        sub={solarSub}
        to={solarSub ? "/solaire" : undefined}
        color={COLOR.solar}
      />
    )
  }
  if (roles.battery) {
    flows.push({
      key: "battery",
      power: live.battery,
      toward: (live.battery ?? 0) > 0 ? "left" : "right",
      color: COLOR.battery,
    })
    sources.push(
      <FlowNode
        key="battery"
        icon={BatteryCharging}
        label={t("Batterie")}
        value={watts(live.battery)}
        sub={
          live.battery === null || Math.abs(live.battery) < 5
            ? t("au repos")
            : live.battery > 0
              ? t("en charge")
              : t("restitue")
        }
        color={COLOR.battery}
      />
    )
  }
  if (roles.grid) {
    flows.push({
      key: "grid",
      power: live.grid,
      toward: (live.grid ?? 0) < 0 ? "left" : "right",
      color: COLOR.grid,
    })
    sources.push(
      <FlowNode
        key="grid"
        icon={UtilityPole}
        label={t("Réseau électrique")}
        value={watts(live.grid)}
        sub={(live.grid ?? 0) < 0 ? t("injectés") : t("tirés du réseau")}
        color={COLOR.grid}
      />
    )
  }
  const consumers = [
    ...live.consumers.slice(0, 4).map((c, i) => ({
      key: `${c.name}-${c.device_id}-${c.room_id}`,
      label: c.name,
      power: c.power,
      measuredAt: c.measured_at,
      color: CONSUMER_COLORS[i % CONSUMER_COLORS.length],
    })),
    ...(live.other !== null && live.consumers.length > 0
      ? [
          {
            key: "other",
            label: t("Autres usages"),
            power: live.other,
            measuredAt: undefined,
            color: COLOR.other,
          },
        ]
      : []),
  ]
  for (const c of consumers)
    flows.push({
      key: `use-${c.key}`,
      // A power told late is not what flows now.
      power: c.measuredAt === undefined ? c.power : 0,
      toward: "right",
      color: c.color,
    })
  const covered =
    live.home && live.grid !== null && (roles.solar || roles.battery)
      ? ratio(live.home - Math.max(0, live.grid), live.home)
      : null
  const surplus = (live.grid ?? 0) < 0 ? -(live.grid ?? 0) : null

  return (
    <Card className="h-full rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle>{t("En ce moment")}</CardTitle>
          <CardDescription>
            {t(
              "Mis à jour toutes les 5 s · les points vont dans le sens de l'énergie"
            )}
          </CardDescription>
        </div>
        {surplus !== null && (
          <Badge variant="outline" className="gap-1.5">
            <span className="size-2 rounded-full bg-success" />
            {t("Surplus {power}", { power: watts(surplus) })}
          </Badge>
        )}
      </CardHeader>
      <CardContent>
        <div
          ref={box}
          className="relative grid items-center gap-4 md:grid-cols-[12rem_minmax(3rem,1fr)_auto_minmax(3rem,1fr)_12rem] md:gap-x-0 md:gap-y-4"
        >
          <FlowCurves flows={flows} paths={paths} />
          <div className="flex flex-col gap-3 md:col-start-1 md:gap-8">
            {sources.map((node, i) => (
              <div
                key={flows[i].key}
                data-flow-node={flows[i].key}
                data-side="left"
              >
                {node}
              </div>
            ))}
          </div>
          <div
            data-flow-hub
            className="relative mx-auto grid size-40 place-items-center rounded-full border-8 border-muted bg-card text-center md:col-start-3"
          >
            <div>
              <div className="text-xs text-muted-foreground">{t("Maison")}</div>
              <div className="tabular font-heading text-2xl font-semibold">
                {watts(live.home)}
              </div>
              {covered !== null && (
                <div className="text-xs text-primary">
                  {t("{share} couverts", { share: percent(covered) })}
                </div>
              )}
            </div>
          </div>
          <div className="flex flex-col gap-3 md:col-start-5">
            {consumers.map((c) => (
              <div
                key={c.key}
                data-flow-node={`use-${c.key}`}
                data-side="right"
              >
                <FlowNode
                  icon={Plug}
                  label={c.label}
                  value={watts(c.power)}
                  sub={
                    c.measuredAt === undefined
                      ? undefined
                      : t("moyenne jusqu'à {time}", { time: time(c.measuredAt) })
                  }
                  color={c.color}
                />
              </div>
            ))}
          </div>
        </div>
      </CardContent>
    </Card>
  )
}

const curveConfig = {
  solar: { label: t("Production"), color: COLOR.solar },
  home: { label: t("Consommation"), color: COLOR.home },
  grid: { label: t("Réseau (+ tiré / − injecté)"), color: COLOR.grid },
  battery: {
    label: t("Batterie (+ charge / − restitue)"),
    color: COLOR.battery,
  },
  linky: { label: t("Linky (Enedis)"), color: COLOR.linky },
} satisfies ChartConfig

export function DayCurve({
  date,
  today,
  onDate,
  live,
}: {
  date: string
  today: string
  onDate: (d: string) => void
  live: EnergyLive
}) {
  const installation = useChosenInstallation()?.id
  const day = useQuery({
    queryKey: ["energy-day", date, installation],
    queryFn: () => api.energyDay(date, installation),
    refetchInterval: date === today ? 60_000 : false,
  })
  const { hidden, toggle } = useHidden()
  const kw = (v: number | null) => (v === null ? null : v / 1000)
  const linkyAt = new Map((day.data?.linky ?? []).map((p) => [p.ts, p.power]))
  // A day without a grid measure: its half hours come from Linky, drawn dashed.
  const fromLinky = day.data?.source === "linky"
  const points = (day.data?.points ?? []).map((p) => ({
    ts: p.ts,
    solar: kw(p.solar),
    home: kw(p.home),
    grid: kw(p.grid),
    battery: kw(p.battery),
    linky: kw(linkyAt.get(p.ts) ?? null),
  }))
  const filled = points.filter((p) => p.home !== null || p.grid !== null).length
  const measured = filled > 0
  // A lone point draws no line: dots until the day has a few.
  const dot = filled < 4 ? { r: 2.5 } : false
  const from = points[0]?.ts ?? 0
  const until = from + (day.data ? day.data.bucket * points.length : 86_400)
  const now = day.dataUpdatedAt / 1000
  const series = (
    Object.keys(curveConfig) as (keyof typeof curveConfig)[]
  ).filter((k) =>
    k === "linky" ? linkyAt.size > 0 : k === "home" || live.roles[k]
  )

  return (
    <Card className="h-full rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle className="first-letter:uppercase">
            {date === today ? t("Aujourd'hui") : dayLabel(date, "long")}
          </CardTitle>
          <CardDescription>
            {t("Puissance toutes les 15 minutes")}
          </CardDescription>
        </div>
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
      </CardHeader>
      <CardContent className="space-y-3">
        {day.isLoading ? (
          <Skeleton className="h-72 w-full" />
        ) : !measured ? (
          <div className="flex h-72 items-center justify-center text-center text-sm text-muted-foreground">
            {live.linky === "grid"
              ? t(
                  "Linky donne la veille : cette journée arrive demain matin, relevée par Enedis."
                )
              : t(
                  "Pas encore de relevés ce jour-là : ils s'accumulent toutes les 5 minutes."
                )}
          </div>
        ) : (
          <ChartContainer
            config={curveConfig}
            className="aspect-auto h-72 w-full"
          >
            <ComposedChart data={points} margin={{ left: 0, right: 8 }}>
              <CartesianGrid vertical={false} />
              <XAxis
                dataKey="ts"
                type="number"
                domain={[from, until]}
                scale="time"
                tickFormatter={(ts: number) => time(ts)}
                tickLine={false}
                axisLine={false}
                minTickGap={48}
              />
              <YAxis
                tickLine={false}
                axisLine={false}
                width={56}
                tickFormatter={(v: number) => `${number(v, 1)} kW`}
              />
              <ReferenceLine y={0} stroke="var(--border)" />
              {date === today && now < until && (
                <ReferenceLine
                  x={now}
                  stroke="var(--muted-foreground)"
                  strokeDasharray="3 3"
                />
              )}
              <ChartTooltip
                // Points far apart: the tooltip jumps to the next at once instead of sliding behind the pointer.
                isAnimationActive={false}
                content={
                  <ChartTooltipContent
                    labelFormatter={(_, p) =>
                      p?.[0] ? time(Number(p[0].payload.ts)) : ""
                    }
                    formatter={(value, name, item) => (
                      <div className="flex w-full items-center justify-between gap-4">
                        <span className="flex items-center gap-1.5 text-muted-foreground">
                          <span
                            className="size-2 rounded-[2px]"
                            style={{ background: item.color }}
                          />
                          {curveConfig[name as keyof typeof curveConfig]?.label}
                        </span>
                        <span className="tabular font-medium">
                          {watts(Number(value) * 1000)}
                        </span>
                      </div>
                    )}
                  />
                }
              />
              {live.roles.solar && (
                <Area
                  dataKey="solar"
                  type="monotone"
                  stroke="var(--color-solar)"
                  fill="var(--color-solar)"
                  fillOpacity={0.18}
                  strokeWidth={1.5}
                  dot={dot}
                  connectNulls={false}
                  isAnimationActive={false}
                  hide={hidden.has("solar")}
                />
              )}
              {live.roles.grid && (
                <Line
                  dataKey="grid"
                  type="monotone"
                  stroke="var(--color-grid)"
                  strokeWidth={1.5}
                  strokeDasharray={fromLinky ? "5 4" : undefined}
                  dot={dot}
                  connectNulls={false}
                  isAnimationActive={false}
                  hide={hidden.has("grid")}
                />
              )}
              {linkyAt.size > 0 && (
                <Line
                  dataKey="linky"
                  type="monotone"
                  stroke="var(--color-linky)"
                  strokeWidth={1.5}
                  strokeDasharray="5 4"
                  dot={false}
                  connectNulls
                  isAnimationActive={false}
                  hide={hidden.has("linky")}
                />
              )}
              {live.roles.battery && (
                <Line
                  dataKey="battery"
                  type="monotone"
                  stroke="var(--color-battery)"
                  strokeWidth={1.5}
                  strokeDasharray="4 3"
                  dot={false}
                  connectNulls={false}
                  isAnimationActive={false}
                  hide={hidden.has("battery")}
                />
              )}
              <Line
                dataKey="home"
                type="monotone"
                stroke="var(--color-home)"
                strokeWidth={2}
                strokeDasharray={fromLinky ? "5 4" : undefined}
                dot={dot}
                connectNulls={false}
                isAnimationActive={false}
                hide={hidden.has("home")}
              />
            </ComposedChart>
          </ChartContainer>
        )}
        <Legend
          items={series.map((k) => ({
            key: k,
            label: curveConfig[k].label,
            color: curveConfig[k].color,
          }))}
          hidden={hidden}
          onToggle={toggle}
        />
        {fromLinky && (
          <p className="text-center text-xs text-muted-foreground">
            {t(
              "Pas de mesure du compteur ce jour-là : les demi-heures viennent de Linky (pointillés)."
            )}
          </p>
        )}
      </CardContent>
    </Card>
  )
}

/** A period's step, in words. */
function stepLabel(bucket: number) {
  if (bucket >= 7 * 86_400)
    return t("Puissance moyenne de chaque semaine, et sa pointe")
  if (bucket >= 6 * 3600) return t("Puissance moyenne toutes les 6 heures")
  return t("Puissance moyenne toutes les 2 heures")
}

/**
 * The power of the home over several days: a step that keeps the rhythm of the day up to a month,
 * a point a week beyond (with the week's peak). The hours without a grid measure come from Linky,
 * drawn dashed; Linky itself shows on demand (legend).
 */
export function PeriodCurve({
  days,
  live,
  title,
}: {
  days: number
  live: EnergyLive
  title: string
}) {
  const { hidden, toggle } = useHidden()
  const period = useQuery({
    queryKey: ["energy-period", days],
    queryFn: () => api.energyPeriod(days),
    refetchInterval: 5 * 60_000,
  })
  const kw = (v: number | null | undefined) => (v == null ? null : v / 1000)
  const bucket = period.data?.bucket ?? 7200
  const weekly = bucket >= 7 * 86_400
  // The measured and the filled parts of a series are two lines, the filled one dashed; each
  // keeps the point where the other starts so that they join.
  const raw = period.data?.points ?? []
  const points = raw.map((p, i) => {
    const near = (j: number) => raw[j]?.filled
    const filled = !!p.filled
    const edge = filled !== !!near(i - 1) || filled !== !!near(i + 1)
    return {
      ts: p.ts,
      solar: kw(p.solar),
      home: !filled || edge ? kw(p.home) : null,
      homeLinky: filled || edge ? kw(p.home) : null,
      grid: !filled || edge ? kw(p.grid) : null,
      gridLinky: filled || edge ? kw(p.grid) : null,
      // Linky beside the meter's measure only: where it fills the grid, it is the grid itself.
      linky: p.filled ? null : kw(p.linky),
      peak: weekly ? kw(p.peak) : null,
    }
  })
  const anyFilled = raw.some((p) => p.filled)
  const anyLinky = points.some((p) => p.linky != null)
  const label = (ts: number) =>
    new Date(ts * 1000).toLocaleDateString(
      locale(),
      weekly
        ? { day: "numeric", month: "short" }
        : bucket >= 86_400
          ? { day: "numeric", month: "short" }
          : { weekday: "short", day: "numeric", hour: "2-digit" }
    )
  const items = [
    ...(live.roles.solar
      ? [{ key: "solar", label: curveConfig.solar.label, color: COLOR.solar }]
      : []),
    { key: "home", label: curveConfig.home.label, color: COLOR.home },
    ...(live.roles.grid
      ? [{ key: "grid", label: curveConfig.grid.label, color: COLOR.grid }]
      : []),
    ...(anyFilled
      ? [
          {
            label: t("Relevé par Linky (heures sans mesure du compteur)"),
            color: COLOR.linky,
            dashed: true,
          },
        ]
      : []),
    ...(anyLinky
      ? [{ key: "linky", label: curveConfig.linky.label, color: COLOR.linky }]
      : []),
  ]
  return (
    <Card className="h-full rounded-3xl">
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardDescription>{stepLabel(bucket)}</CardDescription>
      </CardHeader>
      <CardContent className="space-y-3">
        {period.isLoading ? (
          <Skeleton className="h-72 w-full" />
        ) : (
          <ChartContainer
            config={{
              ...curveConfig,
              homeLinky: curveConfig.home,
              gridLinky: curveConfig.grid,
              peak: { label: t("Pointe"), color: COLOR.home },
            }}
            className="aspect-auto h-72 w-full"
          >
            <ComposedChart data={points} margin={{ left: 0, right: 8 }}>
              <CartesianGrid vertical={false} />
              <XAxis
                dataKey="ts"
                type="number"
                domain={["dataMin", "dataMax"]}
                scale="time"
                tickFormatter={label}
                tickLine={false}
                axisLine={false}
                minTickGap={48}
              />
              <YAxis
                tickLine={false}
                axisLine={false}
                width={56}
                tickFormatter={(v: number) => `${number(v, 1)} kW`}
              />
              <ReferenceLine y={0} stroke="var(--border)" />
              <ChartTooltip
                // Points far apart: the tooltip jumps to the next at once instead of sliding behind the pointer.
                isAnimationActive={false}
                content={
                  <ChartTooltipContent
                    labelFormatter={(_, p) =>
                      p?.[0] ? label(Number(p[0].payload.ts)) : ""
                    }
                    formatter={(value, name, item) => (
                      <div className="flex w-full items-center justify-between gap-4">
                        <span className="flex items-center gap-1.5 text-muted-foreground">
                          <span
                            className="size-2 rounded-[2px]"
                            style={{ background: item.color }}
                          />
                          {name === "peak"
                            ? t("Pointe")
                            : String(name).endsWith("Linky")
                              ? t("{series} (Linky)", {
                                  series:
                                    curveConfig[
                                      String(name).replace(
                                        "Linky",
                                        ""
                                      ) as keyof typeof curveConfig
                                    ]?.label ?? "",
                                })
                              : curveConfig[name as keyof typeof curveConfig]
                                  ?.label}
                        </span>
                        <span className="tabular font-medium">
                          {watts(Number(value) * 1000)}
                        </span>
                      </div>
                    )}
                  />
                }
              />
              {weekly && (
                <Area
                  dataKey="peak"
                  type="monotone"
                  stroke="var(--color-home)"
                  strokeOpacity={0.35}
                  fill="var(--color-home)"
                  fillOpacity={0.08}
                  isAnimationActive={false}
                  hide={hidden.has("home")}
                />
              )}
              {live.roles.solar && (
                <Area
                  dataKey="solar"
                  type="monotone"
                  stroke="var(--color-solar)"
                  fill="var(--color-solar)"
                  fillOpacity={0.18}
                  strokeWidth={1.5}
                  dot={false}
                  isAnimationActive={false}
                  hide={hidden.has("solar")}
                />
              )}
              {live.roles.grid && (
                <>
                  <Line
                    dataKey="grid"
                    type="monotone"
                    stroke="var(--color-grid)"
                    strokeWidth={1.5}
                    dot={false}
                    connectNulls={false}
                    isAnimationActive={false}
                    hide={hidden.has("grid")}
                  />
                  <Line
                    dataKey="gridLinky"
                    type="monotone"
                    stroke="var(--color-grid)"
                    strokeWidth={1.5}
                    strokeDasharray="5 4"
                    dot={false}
                    connectNulls={false}
                    isAnimationActive={false}
                    hide={hidden.has("grid")}
                  />
                </>
              )}
              <Line
                dataKey="home"
                type="monotone"
                stroke="var(--color-home)"
                strokeWidth={2}
                dot={false}
                connectNulls={false}
                isAnimationActive={false}
                hide={hidden.has("home")}
              />
              <Line
                dataKey="homeLinky"
                type="monotone"
                stroke="var(--color-linky)"
                strokeWidth={2}
                strokeDasharray="5 4"
                dot={false}
                connectNulls={false}
                isAnimationActive={false}
                hide={hidden.has("home")}
              />
              {anyLinky && (
                <Line
                  dataKey="linky"
                  type="monotone"
                  stroke="var(--color-linky)"
                  strokeWidth={1.5}
                  strokeDasharray="5 4"
                  dot={false}
                  connectNulls
                  isAnimationActive={false}
                  hide={hidden.has("linky")}
                />
              )}
            </ComposedChart>
          </ChartContainer>
        )}
        <Legend items={items} hidden={hidden} onToggle={toggle} />
      </CardContent>
    </Card>
  )
}

/** The legend of a chart: a click on an item shows or hides its series (struck through when hidden). */
export function Legend({
  items,
  hidden,
  onToggle,
}: {
  items: { key?: string; label: string; color: string; dashed?: boolean }[]
  hidden?: Set<string>
  onToggle?: (key: string) => void
}) {
  return (
    <div className="flex flex-wrap justify-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
      {items.map((i) => {
        const off = !!i.key && !!hidden?.has(i.key)
        const mark = (
          <span
            className="size-2.5 rounded-sm"
            style={
              i.dashed
                ? { border: `1.5px dashed ${i.color}` }
                : { background: i.color }
            }
          />
        )
        return i.key && onToggle ? (
          <button
            key={i.label}
            type="button"
            aria-pressed={!off}
            onClick={() => onToggle(i.key!)}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-md px-1.5 py-0.5 hover:bg-muted",
              off && "line-through opacity-50"
            )}
          >
            {mark}
            {i.label}
          </button>
        ) : (
          <span
            key={i.label}
            className="inline-flex items-center gap-1.5 px-1.5"
          >
            {mark}
            {i.label}
          </span>
        )
      })}
    </div>
  )
}

const barsConfig = {
  self_consumed: { label: t("Autoconsommée"), color: COLOR.solar },
  discharged: { label: t("Batterie"), color: COLOR.battery },
  from_grid: { label: t("Réseau électrique"), color: COLOR.grid },
  consumption: { label: t("Consommation"), color: COLOR.grid },
  exported: {
    label: t("Injecté"),
    color: "color-mix(in oklch, var(--warning) 40%, transparent)",
  },
} satisfies ChartConfig

/** Days grouped by month ("YYYY-MM"), for a year. */
function byMonth(days: DayEnergy[]): DayEnergy[] {
  const months: DayEnergy[][] = []
  for (const d of days) {
    const last = months[months.length - 1]
    if (last && last[0].day.slice(0, 7) === d.day.slice(0, 7)) last.push(d)
    else months.push([d])
  }
  return months.map((m) => ({ ...total(m), day: m[0].day.slice(0, 7) }))
}

function barLabel(day: string, style: "long" | "short") {
  if (day.length === 7)
    return new Date(`${day}-15T12:00:00`).toLocaleDateString(
      locale(),
      style === "long"
        ? { month: "long", year: "numeric" }
        : { month: "short", year: "2-digit" }
    )
  return dayLabel(day, style)
}

/**
 * With a solar production: what it gave each day, used on the spot or returned (as the mockup).
 * Without: the energy the home used each day.
 */
export function DayBars({
  days,
  live,
}: {
  days: DayEnergy[]
  live: EnergyLive
}) {
  const { roles } = live
  const { hidden, toggle } = useHidden()
  const rows = days.length > 62 ? byMonth(days) : days
  const data = rows.map((d) => ({
    day: d.day,
    fromLinky: d.source === "linky",
    linky: rows === days && d.source !== "linky" ? (d.linky ?? null) : null,
    self_consumed: roles.solar ? (d.self_consumed ?? 0) : null,
    discharged: null as number | null,
    from_grid: null as number | null,
    consumption: roles.solar ? null : d.consumption,
    exported: roles.solar ? (d.exported ?? 0) : null,
  }))
  const keys = (
    ["self_consumed", "discharged", "from_grid", "consumption"] as const
  ).filter((k) => data.some((d) => d[k] !== null))
  const withExport = roles.solar
  const anyFilled = data.some((d) => d.fromLinky)
  const anyLinky = data.some((d) => d.linky != null)
  const top = Math.max(
    0,
    ...data.map((d) => keys.reduce((a, k) => a + (d[k] ?? 0), 0)),
    ...data.map((d) => d.exported ?? 0)
  )
  const digits = top < 1 ? 2 : top < 10 ? 1 : 0
  return (
    <Card className="h-full rounded-3xl">
      <CardHeader>
        <CardTitle>{rows !== days ? t("Par mois") : t("Par jour")}</CardTitle>
        <CardDescription>
          {roles.solar
            ? t("Production : autoconsommée et injectée")
            : t("Énergie consommée")}
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-3">
        <ChartContainer config={barsConfig} className="aspect-auto h-64 w-full">
          {/* Recharts stacks the bars in the order they appear: a series that comes with the
              data (after the first render) would go on top. Built again when they change. */}
          <ComposedChart
            key={[...keys, withExport].join()}
            data={data}
            margin={{ left: 0, right: 8 }}
          >
            <CartesianGrid vertical={false} />
            <XAxis
              dataKey="day"
              tickFormatter={(d: string) => barLabel(d, "short")}
              tickLine={false}
              axisLine={false}
              minTickGap={16}
            />
            <YAxis
              tickLine={false}
              axisLine={false}
              width={76}
              tickFormatter={(v: number) => `${number(v, digits)} kWh`}
            />
            <ChartTooltip
              // Points far apart: the tooltip jumps to the next at once instead of sliding behind the pointer.
              isAnimationActive={false}
              content={
                <ChartTooltipContent
                  labelFormatter={(d) => barLabel(String(d), "long")}
                  formatter={(value, name, item) => (
                    <div className="flex w-full items-center justify-between gap-4">
                      <span className="flex items-center gap-1.5 text-muted-foreground">
                        <span
                          className="size-2 rounded-[2px]"
                          style={{ background: item.color }}
                        />
                        {barsConfig[name as keyof typeof barsConfig]?.label}
                      </span>
                      <span className="tabular font-medium">
                        {kwh(Number(value))}
                      </span>
                    </div>
                  )}
                />
              }
            />
            {keys.map((k, i) => (
              <Bar
                key={k}
                dataKey={k}
                stackId="used"
                fill={`var(--color-${k})`}
                radius={i === keys.length - 1 && !withExport ? [6, 6, 0, 0] : 0}
                isAnimationActive={false}
                hide={hidden.has(k)}
              >
                {/* A day without a grid measure comes from Linky: dashed, lighter. */}
                {data.map((d) => (
                  <Cell
                    key={d.day}
                    fillOpacity={d.fromLinky ? 0.45 : 1}
                    stroke={d.fromLinky ? COLOR.linky : undefined}
                    strokeDasharray={d.fromLinky ? "3 2" : undefined}
                  />
                ))}
              </Bar>
            ))}
            {withExport && (
              <Bar
                dataKey="exported"
                stackId="used"
                fill="var(--color-exported)"
                radius={[6, 6, 0, 0]}
                isAnimationActive={false}
                hide={hidden.has("exported")}
              />
            )}
            {anyLinky && (
              <Line
                dataKey="linky"
                type="monotone"
                stroke={COLOR.linky}
                strokeWidth={1.5}
                strokeDasharray="5 4"
                dot={false}
                connectNulls
                isAnimationActive={false}
                hide={hidden.has("linky")}
              />
            )}
          </ComposedChart>
        </ChartContainer>
        <Legend
          items={[
            ...[...keys, ...(withExport ? (["exported"] as const) : [])].map(
              (k) => ({
                key: k,
                label: barsConfig[k].label,
                color: barsConfig[k].color,
              })
            ),
            ...(anyFilled
              ? [
                  {
                    label: t(
                      "Relevé par Linky (jours sans mesure du compteur)"
                    ),
                    color: COLOR.linky,
                    dashed: true,
                  },
                ]
              : []),
            ...(anyLinky
              ? [
                  {
                    key: "linky",
                    label: t("Linky (Enedis)"),
                    color: COLOR.linky,
                  },
                ]
              : []),
          ]}
          hidden={hidden}
          onToggle={toggle}
        />
      </CardContent>
    </Card>
  )
}

export function Breakdown({
  totals,
  period,
}: {
  totals: DayEnergy
  period: Period
}) {
  const parts = [
    ...totals.consumers.map((c, i) => ({
      name: c.name,
      energy: c.energy,
      color: CONSUMER_COLORS[i % CONSUMER_COLORS.length],
    })),
    ...(totals.other !== null && totals.other > 0
      ? [{ name: t("Autres usages"), energy: totals.other, color: COLOR.other }]
      : []),
  ].filter((p) => p.energy > 0)
  const all = parts.reduce((a, p) => a + p.energy, 0)
  return (
    <Card className="h-full rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Où va l'énergie")}</CardTitle>
        <CardDescription>
          {period === "day"
            ? t("Consommation du jour par usage")
            : t("Consommation de la période par usage")}
        </CardDescription>
      </CardHeader>
      <CardContent>
        {all <= 0 ? (
          <div className="flex h-44 items-center justify-center text-sm text-muted-foreground">
            {t("Rien de mesuré sur la période.")}
          </div>
        ) : (
          <div className="flex flex-col items-center gap-4 sm:flex-row">
            <div className="relative size-44 shrink-0">
              <ChartContainer config={{}} className="size-44">
                <PieChart>
                  <Pie
                    data={parts}
                    dataKey="energy"
                    nameKey="name"
                    innerRadius={56}
                    outerRadius={80}
                    strokeWidth={2}
                    stroke="var(--card)"
                    isAnimationActive={false}
                  >
                    {parts.map((p) => (
                      <Cell key={p.name} fill={p.color} />
                    ))}
                  </Pie>
                </PieChart>
              </ChartContainer>
              <div className="pointer-events-none absolute inset-0 grid place-items-center text-center">
                <div>
                  <div className="tabular font-heading text-xl font-semibold">
                    {number(all, all < 1 ? 2 : all < 10 ? 1 : 0)}
                  </div>
                  <div className="text-xs text-muted-foreground">kWh</div>
                </div>
              </div>
            </div>
            <ul className="w-full min-w-0 flex-1 divide-y text-sm">
              {parts.map((p) => (
                <li
                  key={p.name}
                  className="flex items-center justify-between gap-3 py-2"
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <span
                      className="size-2.5 shrink-0 rounded-full"
                      style={{ background: p.color }}
                    />
                    <span className="break-words">{p.name}</span>
                  </span>
                  <span className="tabular shrink-0 text-muted-foreground">
                    {percent(p.energy / all)} · {kwh(p.energy)}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}
      </CardContent>
    </Card>
  )
}

/** A production or a consumption by its size: its sign only tells how the clamp is fitted. */
function shownPower(d: DeviceView) {
  const p = d.state?.power
  if (typeof p !== "number") return null
  return d.role === "grid" || d.role === "battery" ? p : Math.abs(p)
}

function roleText(
  d: DeviceView,
  devices: DeviceView[],
  rooms: Map<number, string>
) {
  const measured = devices.find((x) => x.id === d.measures.device_id)
  // As the server counts them: an inverter is a production, a meter of an inverter too.
  if (isInverter(d)) {
    const c = inverterCounting(d, devices)
    if (!c.counted)
      return t("Non comptée : « {name} » mesure déjà la production", {
        name: c.overlap.name,
      })
    return c.by
      ? t("Production solaire, comptée par « {name} »", { name: c.by.name })
      : ROLE_LABEL.solar
  }
  if (d.role && isInverter(measured))
    return t("Production de {name}", { name: measured!.name })
  // As the server counts it: a charger is a consumption, unless a meter on its line measures it.
  if (
    !d.role &&
    d.traits.includes("ev.charger@1") &&
    !devices.some((x) => x.id !== d.id && x.measures.device_id === d.id)
  )
    return t("Consommation, comptée d'office")
  if (!d.role) return t("Non affectée")
  if (d.role !== "consumption") return ROLE_LABEL[d.role]
  const target =
    measured?.name ??
    (d.measures.room_id !== null ? rooms.get(d.measures.room_id) : undefined)
  return target
    ? t("Consommation de {name}", { name: target })
    : t("Autres usages")
}

export function Measures({
  devices,
  totals,
  period,
}: {
  devices: DeviceView[]
  totals: DayEnergy
  period: Period
}) {
  const qc = useQueryClient()
  const admin = currentUser()?.role === "admin"
  const rooms = useAllRooms()
  const roomNames = new Map((rooms.data ?? []).map((r) => [r.id, r.name]))
  const relay = useMutation({
    mutationFn: ({ id, on }: { id: number; on: boolean }) =>
      api.act(id, "switch.relay", "set", { on }),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: ["devices"] })
      // The server reads the plug again 3 s after: its power follows its state late.
      setTimeout(() => qc.invalidateQueries({ queryKey: ["devices"] }), 4_000)
    },
  })
  const measures = devices.filter((d) => d.traits.includes("energy.power@1"))
  const phases = measures.find((d) => typeof d.state?.power_a === "number")
  return (
    <Card className="h-full rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle>{t("Appareils mesurés")}</CardTitle>
          <CardDescription>
            {tn(measures.length, "{n} mesure", "{n} mesures")}
          </CardDescription>
        </div>
        {admin && (
          <Button asChild variant="outline" size="sm">
            <Link to="/settings?tab=modules">{t("Affecter les voies")}</Link>
          </Button>
        )}
      </CardHeader>
      <CardContent className="space-y-4">
        {phases && (
          <div className="grid grid-cols-3 gap-2">
            {(["a", "b", "c"] as const).map((p) => (
              <div key={p} className="rounded-2xl bg-muted/60 px-3 py-2">
                <div className="text-xs text-muted-foreground">
                  {t("Phase {p}", { p: p.toUpperCase() })}
                </div>
                <div className="tabular text-lg font-semibold">
                  {watts(phases.state?.[`power_${p}`] as number)}
                </div>
              </div>
            ))}
          </div>
        )}
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead className="text-left text-xs text-muted-foreground">
              <tr>
                <th className="py-2 pr-3 font-medium">{t("Mesure")}</th>
                <th className="py-2 pr-3 font-medium">{t("Usage")}</th>
                <th className="py-2 pr-3 text-right font-medium">
                  {t("Puissance")}
                </th>
                <th className="py-2 pr-3 text-right font-medium">
                  {period === "day" ? t("Aujourd'hui") : t("Période")}
                </th>
                <th className="py-2 text-right font-medium">{t("Relais")}</th>
              </tr>
            </thead>
            <tbody className="divide-y">
              {measures.map((d) => {
                const e = totals.devices.find((x) => x.device_id === d.id)
                const on = d.state?.on
                return (
                  <tr key={d.id} className={cn(!d.available && "opacity-50")}>
                    <td className="py-2.5 pr-3">
                      <div className="font-medium">{d.name}</div>
                      {/* Where it comes from: two measures may bear the same name. */}
                      <div className="text-xs text-muted-foreground">
                        {DRIVER_LABEL[d.source] ?? d.source}
                      </div>
                    </td>
                    <td className="py-2.5 pr-3 text-muted-foreground">
                      {roleText(d, devices, roomNames)}
                    </td>
                    <td className="tabular py-2.5 pr-3 text-right">
                      {d.available ? watts(shownPower(d)) : "–"}
                    </td>
                    <td className="tabular py-2.5 pr-3 text-right">
                      {e ? kwh(Math.max(e.energy_in, e.energy_out)) : "–"}
                    </td>
                    <td className="py-2.5 text-right">
                      {d.traits.includes("switch.relay@1") &&
                        typeof on === "boolean" && (
                          <Switch
                            checked={on}
                            disabled={!d.can_control || !d.available}
                            loading={
                              relay.isPending && relay.variables?.id === d.id
                            }
                            onCheckedChange={(v) =>
                              relay.mutate({ id: d.id, on: v })
                            }
                            aria-label={t("Relais de {name}", { name: d.name })}
                          />
                        )}
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  )
}

export function NoMeasure() {
  const admin = currentUser()?.role === "admin"
  return (
    <Card className="rounded-3xl">
      <CardContent className="flex flex-col items-center gap-3 py-12 text-center">
        <span className="grid size-12 place-items-center rounded-2xl bg-warning/15 text-warning">
          <Zap className="size-6" />
        </span>
        <div className="font-heading text-lg font-semibold">
          {t("Aucune mesure d'énergie")}
        </div>
        <p className="max-w-md text-sm text-muted-foreground">
          {t(
            "Ajoutez un compteur (Shelly Pro 3EM, Pro EM, prise…) dans Réglages › Modules, puis dites ce que mesure chaque voie : le réseau, la production solaire, ou la consommation d'un appareil."
          )}
        </p>
        {admin && (
          <Button asChild>
            <Link to="/settings?tab=modules">
              {t("Ouvrir Réglages › Modules")}
            </Link>
          </Button>
        )}
      </CardContent>
    </Card>
  )
}

/** Measures set, but no day measured yet nor a live figure. */
export function NoEnergyYet() {
  return (
    <Card className="rounded-3xl">
      <CardContent className="flex flex-col items-center gap-3 py-12 text-center">
        <span className="grid size-12 place-items-center rounded-2xl bg-primary/15 text-primary">
          <Clock className="size-6" />
        </span>
        <div className="font-heading text-lg font-semibold">
          {t("Pas encore de données")}
        </div>
        <p className="max-w-md text-sm text-muted-foreground">
          {t(
            "Les mesures d'énergie apparaîtront ici dès le premier jour relevé."
          )}
        </p>
      </CardContent>
    </Card>
  )
}
