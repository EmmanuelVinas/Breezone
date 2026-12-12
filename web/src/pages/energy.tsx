import { useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { Download } from "lucide-react"
import { api, hasEnergy, hasLiveFigure } from "@/lib/api"
import { time } from "@/lib/format"
import { useChosenInstallation } from "@/lib/selected-installation"
import { t, tn } from "@/lib/i18n"
import { PageHeader } from "@/components/app-shell"
import {
  DRIVER_LABEL,
  downloadCsv,
  isoDay,
  NoEnergyYet,
  NoMeasure,
  type Period,
} from "@/components/energy/sections"
import { Board } from "@/components/overview/board"
import {
  EnergyPeriodContext,
  PERIODS,
  useEnergy,
} from "@/components/overview/energy-blocks"
import { useHomeData } from "@/components/overview/home-data"
import { energyLayout } from "@/components/overview/model"
import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"

const periodLabel = (p: Period) =>
  ({
    day: t("Jour"),
    week: t("7 jours"),
    month: t("30 jours"),
    year: t("Année"),
    years: t("5 ans"),
  })[p]

/** The energy of this server's home: a dashboard of its parts, for a period chosen above. */
export function EnergyPage() {
  const today = isoDay(new Date())
  const [chosen, setPeriod] = useState<Period | null>(null)
  const [date, setDate] = useState(today)
  const home = useHomeData()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const range = useQuery({
    queryKey: ["energy-range"],
    queryFn: api.energyRange,
    staleTime: 3_600_000,
  })
  // The same days as the page's blocks (see useEnergy).
  const installation = useChosenInstallation()?.id
  const days = useQuery({
    queryKey: ["energy-days", 30, installation],
    queryFn: () => api.energyDays(30, installation),
    refetchInterval: 60_000,
  })

  const firstDay = range.data?.first_day
  const age = firstDay
    ? (range.dataUpdatedAt - new Date(`${firstDay}T00:00:00`).getTime()) /
      86_400_000
    : 0
  // Only the periods with something to show (Linky alone has nothing of today), the first one
  // unless another is chosen. The days end today, as the periods of the blocks (see useEnergy).
  const recent = days.data ?? []
  const live = useQuery({
    queryKey: ["energy-live"],
    queryFn: api.energyLive,
  }).data
  const consumers = !!live?.roles.consumption
  const generated = useMemo(
    () => energyLayout(home.priced, consumers),
    [home.priced, consumers]
  )
  const offered: Record<Period, boolean> = {
    day:
      (!!live && hasLiveFigure(live)) ||
      recent.some((d) => d.day === today && hasEnergy(d)),
    week: recent.slice(-7).some(hasEnergy),
    month: recent.some(hasEnergy),
    year: !!firstDay && age > 30,
    years: !!firstDay && age > 365,
  }
  const periods = PERIODS.filter((p) => offered[p])
  const period = chosen && offered[chosen] ? chosen : (periods[0] ?? "day")
  const e = useEnergy(period, date)
  const anyRole = e.live && Object.values(e.live.roles).some(Boolean)
  const measured = (devices.data ?? []).filter(
    (d) => d.source_id !== null && d.traits.includes("energy.power@1")
  )
  const products = [
    ...new Set(
      measured
        .filter((d) => d.role)
        .map((d) => DRIVER_LABEL[d.source] ?? d.source)
    ),
  ]
  const description = measured.length
    ? [...products, tn(measured.length, "{n} mesure", "{n} mesures")]
    : []

  const exportCsv = () => {
    if (period === "day" && e.day)
      downloadCsv(`breezone-energie-${date}.csv`, [
        ["heure", "reseau_w", "solaire_w", "batterie_w", "maison_w"],
        ...e.day.points.map((p) => [
          time(p.ts),
          p.grid,
          p.solar,
          p.battery,
          p.home,
        ]),
      ])
    else
      downloadCsv(`breezone-energie-${e.shown[0]?.day ?? today}-${today}.csv`, [
        [
          "jour",
          "consommation_kwh",
          "importe_kwh",
          "injecte_kwh",
          "production_kwh",
          "autoconsomme_kwh",
          "charge_kwh",
          "decharge_kwh",
        ],
        ...e.shown.map((d) => [
          d.day,
          d.consumption,
          d.imported,
          d.exported,
          d.production,
          d.self_consumed,
          d.charged,
          d.discharged,
        ]),
      ])
  }

  if (!e.live || !days.data || !range.data)
    return (
      <>
        <PageHeader title={t("Énergie")} />
        <Skeleton className="h-96 w-full rounded-3xl" />
      </>
    )
  if (!anyRole)
    return (
      <>
        <PageHeader title={t("Énergie")} />
        <NoMeasure />
      </>
    )
  if (!periods.length)
    return (
      <>
        <PageHeader title={t("Énergie")} />
        <NoEnergyYet />
      </>
    )

  return (
    <EnergyPeriodContext.Provider value={{ period, date, setDate }}>
      <Board
        page="energy"
        title={t("Énergie")}
        description={description}
        // The parts of the page show this server's energy, whatever the installation (or none).
        data={{ ...home.page, live: e.live, energy: true }}
        generated={generated}
        shows={(b) =>
          (b.type !== "price" || home.priced) &&
          // Linky alone gives no live figure: nothing to show there.
          (b.type !== "energy_flow" || (!!live && hasLiveFigure(live)))
        }
        actions={() => (
          <>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={period}
              onValueChange={(v) => v && setPeriod(v as Period)}
              // The period chosen in the accent colour, as the other choices of the pages.
              className="[&_[data-state=on]]:border-primary [&_[data-state=on]]:bg-primary [&_[data-state=on]]:text-primary-foreground"
            >
              {periods.map((p) => (
                <ToggleGroupItem key={p} value={p}>
                  {periodLabel(p)}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
            <Button variant="outline" size="sm" onClick={exportCsv}>
              <Download /> {t("Exporter CSV")}
            </Button>
          </>
        )}
      />
    </EnergyPeriodContext.Provider>
  )
}
