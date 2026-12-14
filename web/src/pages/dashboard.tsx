import { useEffect, useMemo, useState } from "react"
import { Link, useNavigate, useParams } from "react-router"
import {
  goesWith,
  lastInstallationId,
  rememberInstallation,
} from "@/lib/selected-installation"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  CloudOff,
  Home,
  MapPin,
  Power,
  PowerOff,
  RefreshCw,
  Search,
  Settings2,
  Thermometer,
  Trash2,
} from "lucide-react"
import { InstallationDialog } from "@/components/installation-dialog"
import { Confirm } from "@/components/confirm"
import { toast } from "sonner"
import type { CloudInstallation, Installation, Mode, Zone } from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import {
  MODE_ICON,
  MODE_LABEL,
  MODE_TONE,
  formatTemp,
  groupZones,
  systemModePlacement,
  installationAddress,
  stateNumber,
  watts,
} from "@/lib/format"
import { useGroupPower, useZoneControl } from "@/hooks/use-zone-control"
import { cn } from "@/lib/utils"
import { ConfirmDialog } from "@/components/confirm"
import { PageHeader } from "@/components/app-shell"
import { Board } from "@/components/overview/board"
import { useOverview } from "@/components/overview/context"
import { useHomeData } from "@/components/overview/home-data"
import {
  climateLayout,
  isModuleClimate,
  isThermal,
} from "@/components/overview/model"
import {
  HeaterModeToggle,
  HeaterRoomCard,
  MAIN_HEATER_MODES,
  useHeaterModes,
} from "@/components/heaters"
import { heaterModes, heaterRooms, isHeater, sharedMode } from "@/lib/heaters"
import {
  ClimateDeviceCard,
  climateGroupName,
} from "@/components/climate-device-card"
import { brand } from "@/lib/brands"
import { WeatherCard } from "@/components/weather-card"
import { ConnectionDot } from "@/components/connection-badge"
import { ZoneCard } from "@/components/zone-card"
import { Button } from "@/components/ui/button"
import { Badge } from "@/components/ui/badge"
import { Skeleton } from "@/components/ui/skeleton"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { t, tn } from "@/lib/i18n"

/** A stable hue per installation, like the colored cards of the official app. */
function hue(seed: string) {
  let h = 0
  for (const c of seed) h = (h * 31 + c.charCodeAt(0)) % 360
  return h
}

function InstallationTile({
  inst,
  active,
  devices,
}: {
  inst: Installation
  active: boolean
  /** The devices of the modules, shown on a home without Airzone. */
  devices: number
}) {
  const on = inst.zones.filter((z) => z.on).length
  const temps = inst.zones
    .map((z) => z.room_temp)
    .filter((t): t is number => t !== null)
  const avg = temps.length
    ? temps.reduce((a, b) => a + b, 0) / temps.length
    : null
  const h = hue(inst.name)
  return (
    <Link
      to={`/installations/${inst.id}`}
      className={cn(
        "relative flex w-64 shrink-0 snap-start flex-col justify-between overflow-hidden rounded-3xl p-4 text-white shadow-lg transition-all",
        active
          ? "ring-2 ring-primary ring-offset-2 ring-offset-background"
          : "opacity-80 hover:opacity-100"
      )}
      style={{
        background: `linear-gradient(135deg, oklch(0.55 0.16 ${h}), oklch(0.38 0.12 ${(h + 40) % 360}))`,
      }}
    >
      <Home className="absolute -right-4 -bottom-4 size-28 opacity-15" />
      <div className="flex items-center justify-between">
        {inst.airzone ? (
          <span className="inline-flex items-center gap-1.5 rounded-full bg-black/25 px-2.5 py-1 text-[11px] font-medium backdrop-blur">
            <ConnectionDot state={inst.connection.state} className="size-2" />
            {inst.connection.state === "online"
              ? t("Connectée")
              : inst.connection.state === "offline"
                ? t("Hors ligne")
                : t("En attente")}
          </span>
        ) : (
          <span className="inline-flex items-center gap-1.5 rounded-full bg-black/25 px-2.5 py-1 text-[11px] font-medium backdrop-blur">
            <Home className="size-3" /> {t("Maison")}
          </span>
        )}
        {avg !== null && (
          <span className="tabular inline-flex items-center gap-1 text-sm font-semibold">
            <Thermometer className="size-3.5" />
            {formatTemp(avg)}
          </span>
        )}
      </div>
      <div className="mt-8">
        <div className="truncate text-lg leading-tight font-semibold">
          {inst.name}
        </div>
        <div className="truncate text-xs opacity-85">
          {[
            inst.location,
            inst.node && t("via {name}", { name: inst.node.name }),
          ]
            .filter(Boolean)
            .join(" · ") || (inst.airzone ? installationAddress(inst) : "")}
        </div>
        <div className="mt-1 text-xs opacity-85">
          {inst.airzone
            ? tn(on, "{n}/{total} zone allumée", "{n}/{total} zones allumées", {
                total: inst.zones.length,
              })
            : tn(devices, "{n} appareil", "{n} appareils")}
        </div>
      </div>
    </Link>
  )
}

function RemoteTile({ inst }: { inst: CloudInstallation }) {
  const admin = currentUser()?.role === "admin"
  return (
    <Dialog>
      <DialogTrigger asChild>
        <button className="relative flex w-64 shrink-0 snap-start flex-col justify-between overflow-hidden rounded-3xl border border-dashed bg-card/50 p-4 text-left">
          <span className="inline-flex w-fit items-center gap-1.5 rounded-full bg-muted px-2.5 py-1 text-[11px] font-medium text-muted-foreground">
            <CloudOff className="size-3" /> {t("Non jointe")}
          </span>
          <div className="mt-8">
            <div className="truncate text-lg leading-tight font-semibold text-muted-foreground">
              {inst.name}
            </div>
            <div className="truncate text-xs text-muted-foreground">
              {inst.location ?? "—"}
            </div>
            <div className="mt-1 text-xs text-muted-foreground">
              {tn(inst.zones, "{n} zone", "{n} zones")}
            </div>
          </div>
        </button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{inst.name}</DialogTitle>
          <DialogDescription>
            {t(
              "Ce serveur Breezone ne joint pas le WebServer de cette installation à l'adresse indiquée ({address}). Vérifiez qu'il est allumé et sur le même réseau, ou corrigez son adresse.",
              {
                address: inst.access
                  ? `${inst.access.host}${inst.access.port ? `:${inst.access.port}` : ""}`
                  : "—",
              }
            )}
          </DialogDescription>
        </DialogHeader>
        {admin && (
          <Button asChild>
            <Link
              to={`/settings?tab=modules&airzone=installations&access=${encodeURIComponent(inst.cloud_id)}`}
            >
              {t("Configurer l'accès local")}
            </Link>
          </Button>
        )}
      </DialogContent>
    </Dialog>
  )
}

/** Mode selectors of the given systems (one master zone per system). */
function SystemModes({
  masters,
  labelled,
}: {
  masters: Zone[]
  /** Name each system ("Système 2"): the installation has several. */
  labelled: boolean
}) {
  const control = useZoneControl()
  // A mode applies to a whole system: it is confirmed first (an accidental tap is easy).
  const [pending, setPending] = useState<{ zone: Zone; mode: Mode } | null>(
    null
  )
  if (!masters.length) return null
  const apply = ({ zone: m, mode: v }: { zone: Zone; mode: Mode }) =>
    control.mutate(
      { zone: m, cmd: { mode: v } },
      {
        onSuccess: () =>
          toast.success(
            labelled
              ? t("Mode {mode} appliqué au système {id}", {
                  mode: MODE_LABEL[v].toLowerCase(),
                  id: m.system_id,
                })
              : t("Mode {mode} appliqué", {
                  mode: MODE_LABEL[v].toLowerCase(),
                })
          ),
      }
    )
  return (
    <div className="flex flex-wrap gap-3">
      <ConfirmDialog
        open={pending !== null}
        title={t("Passer en mode {mode} ?", {
          mode: pending ? MODE_LABEL[pending.mode].toLowerCase() : "",
        })}
        description={t("Le mode s'applique à toutes les zones du système.")}
        onCancel={() => setPending(null)}
        onConfirm={() => {
          if (pending) apply(pending)
          setPending(null)
        }}
      />
      {masters.map((m) => (
        <div key={m.system_id} className="flex items-center gap-2">
          {labelled && (
            <span className="text-xs text-muted-foreground">
              {t("Système {id}", { id: m.system_id })}
            </span>
          )}
          <ToggleGroup
            type="single"
            value={m.mode ?? undefined}
            onValueChange={(v) =>
              v && v !== m.mode && setPending({ zone: m, mode: v as Mode })
            }
            className="rounded-2xl border bg-card/60 p-1"
          >
            {m.modes.map((mode) => {
              const Icon = MODE_ICON[mode]
              return (
                <Tooltip key={mode}>
                  <TooltipTrigger asChild>
                    <ToggleGroupItem
                      value={mode}
                      aria-label={MODE_LABEL[mode]}
                      className={cn(
                        "rounded-xl",
                        m.mode === mode && MODE_TONE[mode].text
                      )}
                    >
                      <Icon />
                    </ToggleGroupItem>
                  </TooltipTrigger>
                  <TooltipContent>{MODE_LABEL[mode]}</TooltipContent>
                </Tooltip>
              )
            })}
          </ToggleGroup>
        </div>
      ))}
    </div>
  )
}

function ZoneGroup({
  name,
  zones,
  readOnly,
  masters,
  labelled,
  trends,
}: {
  name: string | null
  zones: Zone[]
  readOnly: boolean
  /** Room temperature of the last 24 h, by `system_id-zone_id`. */
  trends: Map<string, [number, number][]>
  /** Systems whose zones all belong to this group: their mode selector sits on its row. */
  masters: Zone[]
  labelled: boolean
}) {
  const power = useGroupPower()
  const on = zones.filter((z) => z.on).length
  return (
    <section className="mb-8">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-baseline gap-3">
          <h2 className="text-lg font-semibold">{name ?? t("Zones")}</h2>
          <span className="text-sm text-muted-foreground">
            {tn(on, "{n}/{total} allumée", "{n}/{total} allumées", {
              total: zones.length,
            })}
          </span>
        </div>
        <div
          className={cn(
            "flex flex-wrap items-center gap-3",
            readOnly && "hidden"
          )}
        >
          <SystemModes masters={masters} labelled={labelled} />
          <div className="flex gap-1">
            <Button
              size="sm"
              variant="ghost"
              disabled={on === zones.length}
              onClick={() =>
                power.mutate({ zones, on: true, label: name ?? undefined })
              }
            >
              <Power /> {t("Tout allumer")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={on === 0}
              onClick={() =>
                power.mutate({ zones, on: false, label: name ?? undefined })
              }
            >
              <PowerOff /> {t("Tout éteindre")}
            </Button>
          </div>
        </div>
      </div>
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {zones.map((z) => (
          <ZoneCard
            key={`${z.system_id}-${z.zone_id}`}
            zone={z}
            readOnly={readOnly}
            trend={trends.get(`${z.system_id}-${z.zone_id}`)}
          />
        ))}
      </div>
    </section>
  )
}

/** A group of zones of the installation shown (`null`: the zones of no group), with their modes. */
export function ClimateZonesBlock({ group }: { group: string | null }) {
  const { installation } = useOverview()
  const zones = useMemo(() => installation?.zones ?? [], [installation])
  // History points are written every 5 minutes: no need to read the trends more often.
  const trendQuery = useQuery({
    queryKey: ["trends", installation?.id],
    queryFn: () => api.trends(installation!.id),
    enabled: installation !== undefined,
    refetchInterval: 300_000,
  })
  const trends = useMemo(
    () =>
      new Map(
        (trendQuery.data ?? []).map((z) => [
          `${z.system_id}-${z.zone_id}`,
          z.points,
        ])
      ),
    [trendQuery.data]
  )
  const modes = useMemo(() => systemModePlacement(zones), [zones])
  const g = groupZones(zones).find((x) => (x.name ?? null) === group)
  if (!installation || !g) return null
  return (
    <ZoneGroup
      name={g.name}
      zones={g.zones}
      readOnly={!installation.controllable}
      masters={modes.byGroup.get(g.name) ?? []}
      labelled={modes.systems > 1}
      trends={trends}
    />
  )
}

/** The heating or cooling devices of a module (`source`: its driver), with what they read. */
export function ClimateDevicesBlock({ source }: { source: string }) {
  const { devices, rooms } = useOverview()
  const mine = devices.filter((d) => d.source === source)
  const climate = mine.filter(isModuleClimate)
  if (climate.length === 0) return null
  const where = [
    ...new Set(
      climate
        .map((d) => rooms.find((r) => r.id === d.room_id)?.name)
        .filter((n): n is string => !!n)
    ),
  ]
  return (
    <section className="mb-8">
      <div className="mb-3 flex items-baseline gap-3">
        <h2 className="text-lg font-semibold">{climateGroupName(source)}</h2>
        <span className="text-sm text-muted-foreground">
          {[...where, brand(source)].join(" · ")}
        </span>
      </div>
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {climate.map((d) => (
          <ClimateDeviceCard
            key={d.id}
            device={d}
            sensors={mine.filter(
              (x) => x.source_id === d.source_id && x.kind === "generic.sensor"
            )}
          />
        ))}
      </div>
    </section>
  )
}

/** The electric heaters of the page by room, with one control for all of them. */
export function HeatersBlock() {
  const { devices, rooms } = useOverview()
  const setModes = useHeaterModes()
  const list = heaterRooms(devices, rooms)
  if (list.length === 0) return null
  const heaters = list.flatMap((r) => r.heaters)
  const power = heaters
    .map((d) => stateNumber(d, "power"))
    .filter((p): p is number => p !== null)
  return (
    <section className="mb-8">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-baseline gap-3">
          <h2 className="text-lg font-semibold">{t("Radiateurs")}</h2>
          <span className="text-sm text-muted-foreground">
            {[
              tn(list.length, "{n} pièce", "{n} pièces"),
              ...(power.length
                ? [watts(power.reduce((a, b) => a + b, 0))]
                : []),
            ].join(" · ")}
          </span>
        </div>
        {list.length > 1 && (
          <div className="flex items-center gap-2">
            <span className="text-sm text-muted-foreground">{t("Tous")}</span>
            <HeaterModeToggle
              value={sharedMode(heaters)}
              allowed={MAIN_HEATER_MODES.filter((m) =>
                heaters.some((d) => heaterModes(d).includes(m))
              )}
              disabled={
                setModes.isPending || !heaters.some((d) => d.can_control)
              }
              onChange={(mode) => setModes.mutate({ heaters, mode })}
              label={t("Mode de tous les radiateurs")}
            />
          </div>
        )}
      </div>
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {list.map((r) => (
          <HeaterRoomCard key={r.key} room={r} devices={devices} />
        ))}
      </div>
    </section>
  )
}

function EmptyState() {
  const admin = currentUser()?.role === "admin"
  return (
    <div className="flex flex-col items-center rounded-3xl border border-dashed bg-card/40 px-6 py-16 text-center">
      <Home className="size-10 text-muted-foreground" />
      <h2 className="mt-4 text-lg font-semibold">{t("Aucune installation")}</h2>
      <p className="mt-1 max-w-md text-sm text-muted-foreground">
        {admin
          ? t(
              "Connectez votre compte Airzone pour tout importer automatiquement, ou recherchez les WebServers Airzone sur votre réseau."
            )
          : t("Un administrateur doit d'abord ajouter une installation.")}
      </p>
      {admin && (
        <div className="mt-6 flex flex-wrap justify-center gap-2">
          <Button asChild>
            <Link to="/settings?tab=modules&airzone=cloud">
              {t("Importer depuis Airzone")}
            </Link>
          </Button>
          <Button asChild variant="outline">
            <Link to="/settings?tab=modules&airzone=installations">
              <Search /> {t("Rechercher sur le réseau")}
            </Link>
          </Button>
        </div>
      )}
    </div>
  )
}

/** The climate of a home without Airzone: it comes from its WebServer, to add. */
function NoAirzone() {
  const admin = currentUser()?.role === "admin"
  return (
    <div className="flex flex-col items-center rounded-3xl border border-dashed bg-card/40 px-6 py-16 text-center">
      <Thermometer className="size-10 text-muted-foreground" />
      <h2 className="mt-4 text-lg font-semibold">
        {t("Pas de climatisation Airzone")}
      </h2>
      <p className="mt-1 max-w-md text-sm text-muted-foreground">
        {admin
          ? t(
              "Airzone est une intégration parmi d'autres : connectez votre compte Airzone, ou recherchez son WebServer sur votre réseau, pour l'ajouter à votre maison."
            )
          : t("Un administrateur doit d'abord ajouter le WebServer Airzone.")}
      </p>
      {admin && (
        <div className="mt-6 flex flex-wrap justify-center gap-2">
          <Button asChild>
            <Link to="/settings?tab=modules&airzone=cloud">
              {t("Importer depuis Airzone")}
            </Link>
          </Button>
          <Button asChild variant="outline">
            <Link to="/settings?tab=modules&airzone=installations">
              <Search /> {t("Rechercher sur le réseau")}
            </Link>
          </Button>
        </div>
      )}
    </div>
  )
}

/**
 * « Mes installations » (the cards, to choose one) or « Confort thermique » (the zones of the one
 * chosen), as in the mockups.
 */
export function DashboardPage({
  view = "installations",
}: {
  view?: "installations" | "climate"
}) {
  const params = useParams()
  const navigate = useNavigate()
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  const cloud = useQuery({ queryKey: ["cloud"], queryFn: api.cloud })
  const home = useHomeData()
  // Settings of the selected installation, for its administrators.
  const [settingsOpen, setSettingsOpen] = useState(false)
  const configs = useQuery({
    queryKey: ["installations"],
    queryFn: api.installations,
  })
  const qc = useQueryClient()
  const remove = useMutation({
    mutationFn: api.deleteInstallation,
    onSuccess: () => {
      toast.success(t("Installation supprimée"))
      for (const key of ["status", "installations", "cloud"])
        qc.invalidateQueries({ queryKey: [key] })
      navigate("/")
    },
    onError: (e) => toast.error(e instanceof Error ? e.message : String(e)),
  })
  const refresh = useMutation({
    mutationFn: api.refreshInstallation,
    onSuccess: (i) => toast.success(t("{name} actualisée", { name: i.name })),
    onError: (e) => toast.error(e instanceof Error ? e.message : String(e)),
  })

  const all = useMemo(() => status.data ?? [], [status.data])
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  // Airzone is one integration among others: Confort thermique shows the installations that
  // have it, or a device of a module that heats or cools (a pellet stove).
  const installations = useMemo(
    () =>
      view === "climate"
        ? all.filter(
            (i) =>
              i.airzone ||
              (devices.data ?? []).some(
                (d) => isThermal(d) && goesWith(d, i, all)
              )
          )
        : all,
    [all, view, devices.data]
  )
  const moduleDevices = (devices.data ?? []).filter(
    (d) => d.installation_id === null
  ).length
  // The last home of this server stays: deleting it only removes its WebServer.
  const lastHome = (i: Installation) =>
    i.access === "local" && all.filter((x) => x.access === "local").length === 1
  // An Airzone account may hold other sites: only those given a local address here are meant
  // to be driven by this server, so only they show up when their WebServer is not reached.
  const remote = (cloud.data?.installations ?? []).filter(
    (c) => !c.reachable && c.access !== null
  )
  const selectedId = Number(
    params.id ?? lastInstallationId() ?? installations[0]?.id
  )
  const selected =
    installations.find((i) => i.id === selectedId) ?? installations[0]
  const groups = useMemo(() => groupZones(selected?.zones ?? []), [selected])
  const modes = useMemo(
    () => systemModePlacement(selected?.zones ?? []),
    [selected]
  )
  useEffect(() => {
    if (selected) rememberInstallation(selected.id)
    if (
      params.id &&
      installations.length &&
      !installations.some((i) => i.id === Number(params.id))
    )
      navigate("/", { replace: true })
  }, [selected, params.id, installations, navigate])

  if (status.isLoading) {
    return (
      <div className="space-y-6">
        <Skeleton className="h-9 w-64" />
        <div className="flex gap-4">
          <Skeleton className="h-36 w-64 rounded-3xl" />
          <Skeleton className="h-36 w-64 rounded-3xl" />
        </div>
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          {[0, 1, 2].map((i) => (
            <Skeleton key={i} className="h-44 rounded-3xl" />
          ))}
        </div>
      </div>
    )
  }

  const settingsDialog = settingsOpen && selected && (
    <InstallationDialog
      initial={configs.data?.find((c) => c.id === selected.id)}
      onClose={() => setSettingsOpen(false)}
    />
  )
  if (view === "climate" && selected) {
    const here = (devices.data ?? []).filter((d) => goesWith(d, selected, all))
    const sources = [
      ...new Set(here.filter(isModuleClimate).map((d) => d.source)),
    ]
    const intro = (
      <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0">
          <h2 className="truncate text-xl font-semibold">{selected.name}</h2>
          <div className="mt-1 flex flex-wrap items-center gap-3 text-sm text-muted-foreground">
            {selected.location && (
              <span className="inline-flex items-center gap-1">
                <MapPin className="size-3.5" /> {selected.location}
              </span>
            )}
            {!selected.enabled && (
              <Badge variant="secondary">{t("Désactivée")}</Badge>
            )}
            {selected.airzone && (
              <Button
                variant="ghost"
                size="icon"
                className="size-7"
                onClick={() => refresh.mutate(selected.id)}
                aria-label={t("Actualiser")}
              >
                <RefreshCw
                  className={cn(refresh.isPending && "animate-spin")}
                />
              </Button>
            )}
            {selected.rights.admin && (
              <>
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-7"
                  onClick={() => setSettingsOpen(true)}
                  aria-label={t("Réglages de l'installation")}
                >
                  <Settings2 />
                </Button>
                <Confirm
                  title={t("Supprimer « {name} » ?", {
                    name: selected.name,
                  })}
                  description={
                    lastHome(selected)
                      ? t(
                          "Le WebServer est retiré de cette maison : ses zones et leur historique sont supprimés. La maison, ses pièces et ses appareils restent. Le WebServer n'est pas modifié."
                        )
                      : t(
                          "Son historique et ses réglages Breezone seront supprimés. Le WebServer n'est pas modifié."
                        )
                  }
                  onConfirm={() => remove.mutate(selected.id)}
                >
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-7"
                    aria-label={t("Supprimer")}
                  >
                    <Trash2 />
                  </Button>
                </Confirm>
              </>
            )}
          </div>
        </div>
        {selected.controllable && (
          <SystemModes masters={modes.header} labelled={modes.systems > 1} />
        )}
      </div>
    )
    const heated = here.some(isHeater)
    if (
      selected.airzone &&
      selected.zones.length === 0 &&
      !sources.length &&
      !heated
    )
      return (
        <>
          <PageHeader title={t("Confort thermique")} />
          {intro}
          <div className="rounded-3xl border border-dashed p-10 text-center text-sm text-muted-foreground">
            {selected.connection.state === "offline"
              ? selected.node
                ? t(
                    "Le serveur {node} ne transmet pas cette installation : {error}",
                    {
                      node: selected.node.name,
                      error: selected.connection.last_error ?? "",
                    }
                  )
                : t("Le WebServer {address} ne répond pas : {error}", {
                    address: `${selected.host}:${selected.port}`,
                    error: selected.connection.last_error ?? "",
                  })
              : t("En attente des données du WebServer…")}
          </div>
          {settingsDialog}
        </>
      )
    return (
      <>
        <Board
          page="climate"
          title={t("Confort thermique")}
          data={{ ...home.page, installation: selected, devices: here }}
          generated={climateLayout(
            groups.map((g) => g.name),
            sources,
            heated
          )}
          intro={intro}
        />
        {settingsDialog}
      </>
    )
  }

  return (
    <>
      <PageHeader
        title={
          view === "climate" ? t("Confort thermique") : t("Mes installations")
        }
        actions={
          view === "installations" &&
          selected?.rights.admin && (
            <Button
              variant="outline"
              size="sm"
              onClick={() => setSettingsOpen(true)}
            >
              <Settings2 />{" "}
              {t("Réglages de « {name} »", { name: selected.name })}
            </Button>
          )
        }
      />
      {view === "climate" && all.length > 0 && installations.length === 0 ? (
        <NoAirzone />
      ) : installations.length === 0 && remote.length === 0 ? (
        <EmptyState />
      ) : (
        <>
          {view === "installations" && (
            <div className="-mx-4 mb-6 flex snap-x [scrollbar-width:none] gap-4 overflow-x-auto px-4 pt-1.5 pb-2.5 md:-mx-1.5 md:px-1.5">
              {installations.map((i) => (
                <InstallationTile
                  key={i.id}
                  inst={i}
                  active={i.id === selected?.id}
                  devices={moduleDevices}
                />
              ))}
              {remote.map((c) => (
                <RemoteTile key={c.cloud_id} inst={c} />
              ))}
            </div>
          )}
          {view === "installations" && <WeatherCard />}
        </>
      )}
      {settingsOpen && selected && (
        <InstallationDialog
          initial={configs.data?.find((c) => c.id === selected.id)}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </>
  )
}
