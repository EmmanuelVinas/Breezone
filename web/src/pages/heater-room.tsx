import { useState } from "react"
import { Link, useParams } from "react-router"
import { useQueries, useQuery } from "@tanstack/react-query"
import { CartesianGrid, Line, LineChart, XAxis, YAxis } from "recharts"
import { ArrowLeft, Droplet, Flame } from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import { brand } from "@/lib/brands"
import { dateTime, formatTemp, stateNumber, time, watts } from "@/lib/format"
import { locale, t, tn } from "@/lib/i18n"
import { useChosenRooms } from "@/lib/selected-installation"
import { cn } from "@/lib/utils"
import {
  HEATER_MODE_ICON,
  HEATER_MODE_LABEL,
  HEATER_MODE_TONE,
  HeaterModeToggle,
  HeaterStatus,
  useHeaterModes,
} from "@/components/heaters"
import {
  HEATER_MODES,
  commonModes,
  heaterMode,
  heaterModes,
  heaterRooms,
  roomReadings,
  sharedMode,
  type HeaterMode,
  type HeaterRoom,
} from "@/lib/heaters"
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
  type ChartConfig,
} from "@/components/ui/chart"
import { Skeleton } from "@/components/ui/skeleton"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import {
  PERIOD_HOURS,
  PERIOD_LABEL,
  bucketFor,
  type HistoryPeriod,
} from "@/lib/periods"

/** The mode of the room: every mode its heaters all take, with their names. */
function RoomModes({ room }: { room: HeaterRoom }) {
  const setModes = useHeaterModes()
  const current = sharedMode(room.heaters)
  const allowed = commonModes(room.heaters)
  const canDrive = room.heaters.some((d) => d.can_control && d.available)
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Mode")}</CardTitle>
        {(room.heaters.length > 1 || allowed.includes("comfort_1")) && (
          <CardDescription>
            {[
              ...(room.heaters.length > 1
                ? [t("Le mode s'applique à tous les radiateurs de la pièce.")]
                : []),
              ...(allowed.includes("comfort_1")
                ? [t("Confort -1 et -2 : un et deux degrés sous Confort.")]
                : []),
            ].join(" ")}
          </CardDescription>
        )}
      </CardHeader>
      <CardContent>
        <div className="grid grid-cols-3 gap-2 sm:grid-cols-4">
          {HEATER_MODES.filter((m) => allowed.includes(m)).map((m) => {
            const Icon = HEATER_MODE_ICON[m]
            const active = current === m
            const tone = HEATER_MODE_TONE[m]
            return (
              <button
                key={m}
                type="button"
                disabled={!canDrive || setModes.isPending}
                aria-pressed={active}
                onClick={() =>
                  !active && setModes.mutate({ heaters: room.heaters, mode: m })
                }
                className={cn(
                  "flex flex-col items-center gap-2 rounded-2xl border p-3 text-xs font-medium transition-colors hover:bg-muted disabled:opacity-50",
                  active && cn("ring-2", tone.ring, tone.bg, tone.text)
                )}
              >
                <Icon className="size-5" />
                {HEATER_MODE_LABEL[m]}
              </button>
            )
          })}
        </div>
      </CardContent>
    </Card>
  )
}

/** Each heater of the room, with its own mode. */
function RoomHeaters({ room }: { room: HeaterRoom }) {
  const setModes = useHeaterModes()
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Radiateurs")}</CardTitle>
        {room.heaters.length > 1 && (
          <CardDescription>
            {t(
              "Chacun peut garder son propre mode jusqu'au prochain changement de la pièce."
            )}
          </CardDescription>
        )}
      </CardHeader>
      <CardContent className="divide-y">
        {room.heaters.map((d) => {
          const power = stateNumber(d, "power")
          return (
            <div
              key={d.id}
              className="flex flex-wrap items-center justify-between gap-3 py-3 first:pt-0 last:pb-0"
            >
              <div className="min-w-0">
                <div className="truncate font-medium">{d.name}</div>
                <div className="text-xs text-muted-foreground">
                  {[
                    brand(d.source),
                    ...(power !== null ? [watts(power)] : []),
                    ...(d.available ? [] : [t("indisponible")]),
                  ].join(" · ")}
                </div>
              </div>
              {room.heaters.length > 1 && (
                <HeaterModeToggle
                  value={heaterMode(d)}
                  modes={heaterModes(d)}
                  allowed={heaterModes(d)}
                  disabled={
                    !d.can_control || !d.available || setModes.isPending
                  }
                  onChange={(mode) => setModes.mutate({ heaters: [d], mode })}
                  label={t("Mode de {name}", { name: d.name })}
                />
              )}
            </div>
          )
        })}
      </CardContent>
    </Card>
  )
}

const chartConfig = {
  room_temp: { label: t("Température"), color: "var(--heat)" },
} satisfies ChartConfig

/** The temperature of the room over a period: the mean of what its heaters read, else its sensors. */
function RoomHistory({
  room,
  devices,
}: {
  room: HeaterRoom
  devices: DeviceView[]
}) {
  const [period, setPeriod] = useState<HistoryPeriod>("24h")
  const heaters = room.heaters.filter(
    (d) => stateNumber(d, "room_temp") !== null
  )
  const sensors = devices.filter(
    (d) =>
      room.room !== null &&
      d.room_id === room.room.id &&
      stateNumber(d, "temperature") !== null
  )
  const field = heaters.length ? "room_temp" : "temperature"
  const readers = heaters.length ? heaters : sensors
  const histories = useQueries({
    queries: readers.map((d) => ({
      queryKey: ["device-history-over", d.id, period],
      queryFn: () =>
        api.deviceHistoryOver(d.id, PERIOD_HOURS[period], bucketFor(period)),
      refetchInterval: 5 * 60_000,
    })),
  })
  if (readers.length === 0) return null
  const byTs = new Map<number, number[]>()
  for (const h of histories)
    for (const [ts, v] of h.data?.series[field] ?? [])
      byTs.set(ts, [...(byTs.get(ts) ?? []), v])
  const data = [...byTs.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([ts, v]) => ({
      ts,
      room_temp: v.reduce((a, b) => a + b, 0) / v.length,
    }))
  const loading = histories.some((h) => h.isLoading)
  const tick = (ts: number) =>
    period === "24h"
      ? time(ts)
      : new Date(ts * 1000).toLocaleDateString(locale(), {
          day: "2-digit",
          month: "2-digit",
        })
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-4">
        <CardTitle>{t("Historique")}</CardTitle>
        <ToggleGroup
          type="single"
          value={period}
          onValueChange={(v) => v && setPeriod(v as HistoryPeriod)}
          variant="outline"
          size="sm"
        >
          {(["24h", "7d", "30d", "1y"] as HistoryPeriod[]).map((p) => (
            <ToggleGroupItem key={p} value={p}>
              {PERIOD_LABEL[p]}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </CardHeader>
      <CardContent>
        {loading ? (
          <Skeleton className="h-64 w-full" />
        ) : data.length < 2 ? (
          <div className="flex h-64 items-center justify-center text-sm text-muted-foreground">
            {t(
              "Pas encore assez de relevés : ils s'accumulent toutes les 5 minutes."
            )}
          </div>
        ) : (
          <ChartContainer
            config={chartConfig}
            className="aspect-auto h-64 w-full"
          >
            <LineChart data={data} margin={{ left: 0, right: 8 }}>
              <CartesianGrid vertical={false} />
              <XAxis
                dataKey="ts"
                type="number"
                domain={["dataMin", "dataMax"]}
                scale="time"
                tickFormatter={tick}
                tickLine={false}
                axisLine={false}
                minTickGap={56}
              />
              <YAxis
                tickLine={false}
                axisLine={false}
                width={36}
                domain={["dataMin - 1", "dataMax + 1"]}
                tickFormatter={(v: number) => `${Math.round(v)}°`}
              />
              <ChartTooltip
                content={
                  <ChartTooltipContent
                    labelFormatter={(_, p) =>
                      p?.[0] ? dateTime(Number(p[0].payload.ts)) : ""
                    }
                    formatter={(v) => formatTemp(Number(v))}
                  />
                }
              />
              <Line
                dataKey="room_temp"
                stroke="var(--color-room_temp)"
                strokeWidth={2}
                dot={false}
                isAnimationActive={false}
              />
            </LineChart>
          </ChartContainer>
        )}
      </CardContent>
    </Card>
  )
}

function RoomDetail({
  room,
  devices,
}: {
  room: HeaterRoom
  devices: DeviceView[]
}) {
  const mode: HeaterMode | null = sharedMode(room.heaters)
  const tone = mode && mode !== "off" ? HEATER_MODE_TONE[mode] : null
  const { temp, humidity, power } = roomReadings(room, devices)
  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,420px)_1fr]">
      <Card className="relative self-start overflow-hidden rounded-3xl">
        {tone && (
          <div
            className={cn(
              "pointer-events-none absolute -top-24 left-1/2 size-72 -translate-x-1/2 rounded-full blur-3xl",
              tone.bg
            )}
          />
        )}
        <CardContent className="relative flex flex-col items-center gap-6 pt-6">
          <div className="py-8 text-center">
            <div className="text-xs tracking-[0.12em] text-muted-foreground uppercase">
              {t("Ambiante")}
            </div>
            <div className="tabular text-8xl leading-none font-semibold tracking-tight">
              {formatTemp(temp)}
            </div>
            <div className="mt-3 flex justify-center text-sm">
              <HeaterStatus heaters={room.heaters} />
            </div>
          </div>
          <div className="grid w-full grid-cols-2 gap-3 text-sm">
            <div className="rounded-2xl bg-muted/50 p-3">
              <div className="inline-flex items-center gap-1 text-muted-foreground">
                <Flame className="size-3.5" /> {t("Puissance")}
              </div>
              <div className="tabular text-xl font-semibold">
                {watts(power)}
              </div>
            </div>
            <div className="rounded-2xl bg-muted/50 p-3">
              <div className="inline-flex items-center gap-1 text-muted-foreground">
                <Droplet className="size-3.5" /> {t("Humidité")}
              </div>
              <div className="tabular text-xl font-semibold">
                {humidity !== null ? `${Math.round(humidity)} %` : "–"}
              </div>
            </div>
          </div>
        </CardContent>
      </Card>
      <div className="flex flex-col gap-6">
        <RoomModes room={room} />
        <RoomHeaters room={room} />
        <RoomHistory room={room} devices={devices} />
      </div>
    </div>
  )
}

/** The page of a room heated by electric heaters, as the page of a zone. */
export function HeaterRoomPage() {
  const { key } = useParams()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const rooms = useChosenRooms()
  const room = heaterRooms(devices.data ?? [], rooms ?? []).find(
    (r) => r.key === key
  )
  return (
    <>
      <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <Button asChild variant="ghost" size="icon" className="rounded-full">
            <Link to="/climatisation" aria-label={t("Retour")}>
              <ArrowLeft />
            </Link>
          </Button>
          <div>
            <h1 className="font-heading text-2xl font-semibold tracking-tight">
              {room?.name ?? t("Radiateurs")}
            </h1>
            {room && (
              <p className="text-sm text-muted-foreground">
                {tn(room.heaters.length, "{n} radiateur", "{n} radiateurs")}
              </p>
            )}
          </div>
        </div>
      </div>
      {devices.isLoading || !rooms ? (
        <Skeleton className="h-96 rounded-3xl" />
      ) : room ? (
        <RoomDetail room={room} devices={devices.data ?? []} />
      ) : (
        <p className="text-muted-foreground">{t("Pièce introuvable.")}</p>
      )}
    </>
  )
}
