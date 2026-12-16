import { useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { ChevronDown, ChevronRight, Grid2x2, House } from "lucide-react"
import { useAllRooms } from "@/lib/selected-installation"
import type {
  BreezoneNode,
  DeviceGrant,
  DeviceView,
  SharePartId,
  UserGrants,
} from "@/lib/api"
import { api } from "@/lib/api"
import { deviceType, DeviceTypeIcon, typeOrder } from "@/lib/device-icons"
import { t, tn } from "@/lib/i18n"
import { RoomIcon } from "@/lib/room-icons"
import {
  grantOf,
  homeLevel,
  homeOf,
  inherited,
  LOCAL_HOME,
  withGrant,
  withHomeLevel,
  type Level,
} from "@/lib/user-access"
import { cn } from "@/lib/utils"
import { devicePart, PARTS } from "@/components/share-parts"
import { Switch } from "@/components/ui/switch"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"

const LEVELS: Record<Level, string> = {
  none: t("Aucun accès"),
  read: t("Lecture seule"),
  control: t("Pilotage"),
  admin: t("Administrateur"),
}

/** The parts a user may be given (the accounts' readings come with Énergie). */
const DEVICE_PARTS = PARTS.filter((p) => p.id !== "accounts")

function LevelPick({
  value,
  onChange,
  label,
  levels,
  extra,
  className,
}: {
  value: string
  onChange: (v: string) => void
  label: string
  levels: Level[]
  /** Choices before the levels (« Sur mesure », « Comme la famille »). */
  extra?: { value: string; label: string; disabled?: boolean }[]
  className?: string
}) {
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger className={cn("w-44", className)} aria-label={label}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {extra?.map((e) => (
          <SelectItem key={e.value} value={e.value} disabled={e.disabled}>
            {e.label}
          </SelectItem>
        ))}
        {levels.map((l) => (
          <SelectItem key={l} value={l}>
            {LEVELS[l]}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

function Row({
  icon,
  label,
  sub,
  hint,
  off,
  children,
}: {
  icon?: React.ReactNode
  label: string
  sub?: string
  /** What it already has from a wider grant. */
  hint?: string
  off?: boolean
  children: React.ReactNode
}) {
  return (
    <div
      className={cn(
        "flex flex-wrap items-center gap-3 rounded-xl border p-2.5 text-sm",
        off && "opacity-50"
      )}
    >
      {icon}
      <span className="min-w-0 flex-1">
        {label}
        {sub && (
          <span className="block text-xs text-muted-foreground">{sub}</span>
        )}
      </span>
      {hint && <span className="text-xs text-muted-foreground">{hint}</span>}
      {children}
    </div>
  )
}

function Fold({
  title,
  sub,
  children,
}: {
  title: string
  sub: string
  children: React.ReactNode
}) {
  const [open, setOpen] = useState(false)
  return (
    <div className="grid gap-2">
      <button
        type="button"
        className="flex items-center gap-1.5 text-left text-xs font-medium text-muted-foreground"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {open ? (
          <ChevronDown className="size-3.5" />
        ) : (
          <ChevronRight className="size-3.5" />
        )}
        {title}
        <span className="font-normal">· {sub}</span>
      </button>
      {open && <div className="grid gap-2 pl-5">{children}</div>}
    </div>
  )
}

function Section({
  title,
  sub,
  children,
}: {
  title: string
  sub?: string
  children: React.ReactNode
}) {
  return (
    <div className="grid gap-2">
      <div className="text-xs font-medium text-muted-foreground">
        {title}
        {sub && <span className="font-normal"> · {sub}</span>}
      </div>
      {children}
    </div>
  )
}

/** "Pilotage par la famille", "Lecture seule par la pièce"… */
function inheritedHint(level: Level) {
  if (level === "none") return t("rien par la famille ni la pièce")
  return level === "read"
    ? t("Lecture seule par la famille ou la pièce")
    : t("Pilotage par la famille ou la pièce")
}

type Home = {
  id: number
  name: string
  /** A server it receives: the parts it shares (null: its installations only). */
  node?: BreezoneNode
}

function HomeCard({
  home,
  devices,
  value,
  onChange,
  defaultOpen,
}: {
  home: Home
  devices: DeviceView[]
  value: UserGrants
  onChange: (v: UserGrants) => void
  defaultOpen: boolean
}) {
  const [open, setOpen] = useState(defaultOpen)
  const rooms = useAllRooms().data ?? []
  const { grants } = value
  const set = (scope: DeviceGrant["scope"], ref: string, l: Level | null) =>
    onChange({ ...value, grants: withGrant(grants, home.id, scope, ref, l) })
  const count = (pick: (d: DeviceView) => boolean) =>
    tn(devices.filter(pick).length, "{n} appareil", "{n} appareils")
  const level = homeLevel(grants, home.id)
  const shared = (part: SharePartId) =>
    !home.node ||
    devices.some((d) => devicePart(d) === part) ||
    (home.node.shared?.parts.some((p) => p.part === part) ?? false)
  const parts = DEVICE_PARTS.filter(
    (p) =>
      devices.some((d) => devicePart(d) === p.id) ||
      (home.node && !shared(p.id))
  )
  const usedRooms = rooms.filter((r) => devices.some((d) => d.room_id === r.id))
  const sorted = [...devices].sort(
    (a, b) =>
      typeOrder(deviceType(a)) - typeOrder(deviceType(b)) ||
      a.name.localeCompare(b.name)
  )
  const routines = value.routines.includes(home.id)
  const Icon = home.node ? Grid2x2 : House

  return (
    <div className="rounded-2xl border p-3">
      <div className="flex flex-wrap items-center gap-3">
        <Icon className="size-4 text-muted-foreground" aria-hidden />
        <button
          type="button"
          className="min-w-0 flex-1 text-left text-sm"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          <span className="font-medium">{home.name}</span>{" "}
          <span className="text-xs text-muted-foreground">
            · {home.node ? t("reçue d'un autre serveur") : t("ce serveur")}
          </span>
          {!open && (
            <span className="block text-xs text-muted-foreground">
              {homeSummary(grants, home.id)}
            </span>
          )}
        </button>
        <LevelPick
          label={t("Toute l'installation {name}", { name: home.name })}
          value={level}
          levels={["none", "read", "control", "admin"]}
          extra={[{ value: "custom", label: t("Sur mesure"), disabled: true }]}
          onChange={(l) =>
            onChange({
              ...value,
              grants: withHomeLevel(grants, home.id, l as Level),
            })
          }
        />
        <button
          type="button"
          className="text-muted-foreground"
          aria-label={open ? t("Replier") : t("Déplier")}
          onClick={() => setOpen(!open)}
        >
          {open ? (
            <ChevronDown className="size-4" />
          ) : (
            <ChevronRight className="size-4" />
          )}
        </button>
      </div>
      {open && (
        <div className="mt-3 grid gap-4 border-t pt-3">
          {devices.length === 0 && (
            <p className="text-sm text-muted-foreground">
              {t("Aucun appareil dans cette installation.")}
            </p>
          )}
          {parts.length > 0 && (
            <Section
              title={t("Par famille")}
              sub={
                home.node
                  ? t("ce que {name} partage avec ce serveur", {
                      name: home.name,
                    })
                  : undefined
              }
            >
              {parts.map((p) => {
                const Ico = p.icon
                const ok = shared(p.id)
                return (
                  <Row
                    key={p.id}
                    icon={
                      <Ico
                        className="size-4 text-muted-foreground"
                        aria-hidden
                      />
                    }
                    label={p.id === "other" ? t("Autres") : p.label}
                    sub={
                      p.id === "climate"
                        ? t(
                            "{n} · avec le pilotage : programmations Airzone, noms et groupes des zones",
                            {
                              n: count((d) => devicePart(d) === p.id),
                            }
                          )
                        : count((d) => devicePart(d) === p.id)
                    }
                    off={!ok}
                  >
                    {ok ? (
                      <LevelPick
                        label={p.label}
                        value={
                          grantOf(grants, home.id, "part", p.id)?.permission ??
                          "none"
                        }
                        levels={
                          p.id === "climate"
                            ? ["none", "read", "control", "admin"]
                            : ["none", "read", "control"]
                        }
                        onChange={(l) =>
                          set("part", p.id, l === "none" ? null : (l as Level))
                        }
                      />
                    ) : (
                      <span className="w-44 text-right text-xs text-muted-foreground">
                        {t("non partagé par {name}", { name: home.name })}
                      </span>
                    )}
                  </Row>
                )
              })}
            </Section>
          )}
          {usedRooms.length > 0 && (
            <Fold
              title={t("Par pièce")}
              sub={t("le plus large l'emporte sur la famille")}
            >
              {usedRooms.map((r) => (
                <Row
                  key={r.id}
                  icon={
                    <RoomIcon
                      room={r}
                      className="size-4 text-muted-foreground"
                      aria-hidden
                    />
                  }
                  label={r.name}
                  sub={count((d) => d.room_id === r.id)}
                >
                  <LevelPick
                    label={r.name}
                    value={
                      grantOf(grants, home.id, "room", String(r.id))
                        ?.permission ?? "none"
                    }
                    levels={["none", "read", "control"]}
                    onChange={(l) =>
                      set(
                        "room",
                        String(r.id),
                        l === "none" ? null : (l as Level)
                      )
                    }
                  />
                </Row>
              ))}
            </Fold>
          )}
          {devices.length > 0 && (
            <Fold
              title={t("Appareil par appareil")}
              sub={t("{n}, zones comprises", { n: count(() => true) })}
            >
              {sorted.map((d) => {
                const own = grantOf(grants, home.id, "device", String(d.id))
                return (
                  <Row
                    key={d.id}
                    icon={
                      <DeviceTypeIcon
                        of={deviceType(d)}
                        className="size-4 text-muted-foreground"
                        aria-hidden
                      />
                    }
                    label={d.name}
                    sub={[
                      deviceType(d).label,
                      rooms.find((r) => r.id === d.room_id)?.name,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                    hint={
                      own
                        ? undefined
                        : inheritedHint(inherited(grants, home.id, d))
                    }
                  >
                    <LevelPick
                      label={d.name}
                      value={own?.permission ?? "inherit"}
                      levels={["read", "control"]}
                      extra={[
                        { value: "inherit", label: t("Comme la famille") },
                        { value: "none", label: t("Masqué") },
                      ]}
                      onChange={(l) =>
                        set(
                          "device",
                          String(d.id),
                          l === "inherit" ? null : (l as Level)
                        )
                      }
                    />
                  </Row>
                )
              })}
            </Fold>
          )}
          <Section title={t("Peut aussi")}>
            <label className="flex cursor-pointer items-start gap-3 rounded-xl border p-2.5 text-sm">
              <span className="min-w-0 flex-1">
                {t("Créer et modifier les routines et les automatisations")}
                <span className="block text-xs text-muted-foreground">
                  {t(
                    "Seulement avec les appareils de {name} que ce compte pilote.",
                    { name: home.name }
                  )}
                </span>
              </span>
              <Switch
                checked={routines}
                onCheckedChange={(on) =>
                  onChange({
                    ...value,
                    routines: on
                      ? [
                          ...value.routines.filter((h) => h !== home.id),
                          home.id,
                        ]
                      : value.routines.filter((h) => h !== home.id),
                  })
                }
              />
            </label>
          </Section>
        </div>
      )}
    </div>
  )
}

/**
 * What a user may see and drive, home by home (this server, then each server it receives): the
 * whole home, by part of the menu, by room or device by device (the zones of Airzone included).
 * The most a grant gives wins; a device's own grant decides for it, and may hide it.
 */
export function UserAccessEditor({
  value,
  onChange,
}: {
  value: UserGrants
  onChange: (v: UserGrants) => void
}) {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const installations = useQuery({
    queryKey: ["installations"],
    queryFn: api.installations,
  })
  const nodes = useQuery({ queryKey: ["nodes"], queryFn: api.nodes })
  const identity = useQuery({
    queryKey: ["node-identity"],
    queryFn: api.identity,
  })
  const homes: Home[] = [
    { id: LOCAL_HOME, name: identity.data?.name ?? t("Ce serveur") },
    ...(nodes.data ?? []).map((n) => ({ id: n.id, name: n.name, node: n })),
  ]
  const of = (home: number) =>
    (devices.data ?? []).filter(
      (d) => homeOf(d, installations.data ?? []) === home
    )
  return (
    <div className="grid gap-3">
      {homes.map((h, i) => (
        <HomeCard
          key={h.id}
          home={h}
          devices={of(h.id)}
          value={value}
          onChange={onChange}
          defaultOpen={i === 0}
        />
      ))}
      <p className="text-xs text-muted-foreground">
        {t(
          "Le plus large l'emporte : « Lumières en pilotage » et « Salon en lecture seule » laissent piloter les lumières du salon. Un réglage appareil par appareil décide pour cet appareil, et peut le masquer. Les noms, les pièces et les réglages des appareils restent aux administrateurs."
        )}
      </p>
    </div>
  )
}

/** "Lumières et Volets en pilotage, Confort thermique en lecture · 1 pièce · 2 appareils" */
export function homeSummary(grants: DeviceGrant[], home: number) {
  const mine = grants.filter((g) => g.home === home)
  if (mine.length === 0) return t("rien d'ouvert")
  const all = grantOf(grants, home, "all")
  const byLevel = (l: Level) =>
    mine
      .filter((g) => g.scope === "part" && g.permission === l)
      .map((g) =>
        g.ref === "other"
          ? t("Autres")
          : (PARTS.find((p) => p.id === g.ref)?.label ?? g.ref)
      )
  const parts = [
    ...(all
      ? [t("tout en {level}", { level: LEVELS[all.permission].toLowerCase() })]
      : []),
    ...(["admin", "control", "read"] as const).flatMap((l) => {
      const names = byLevel(l)
      if (!names.length) return []
      return [
        l === "admin"
          ? t("{names} en administration", { names: names.join(", ") })
          : l === "control"
            ? t("{names} en pilotage", { names: names.join(", ") })
            : t("{names} en lecture", { names: names.join(", ") }),
      ]
    }),
  ]
  const rooms = mine.filter((g) => g.scope === "room").length
  const own = mine.filter(
    (g) => g.scope === "device" && g.permission !== "none"
  ).length
  const hidden = mine.filter(
    (g) => g.scope === "device" && g.permission === "none"
  ).length
  return [
    parts.join(", "),
    ...(rooms ? [tn(rooms, "{n} pièce", "{n} pièces")] : []),
    ...(own ? [tn(own, "{n} appareil", "{n} appareils")] : []),
    ...(hidden ? [tn(hidden, "{n} masqué", "{n} masqués")] : []),
  ]
    .filter(Boolean)
    .join(" · ")
}

/** The summary of a user's rights, home by home (the homes with nothing open left out). */
export function userAccessSummary(
  grants: DeviceGrant[],
  names: Map<number, string>
) {
  const homes = [...new Set(grants.map((g) => g.home))].sort((a, b) => a - b)
  if (homes.length === 0) return t("Rien d'ouvert")
  return homes
    .map(
      (h) => `${names.get(h) ?? t("Ce serveur")} : ${homeSummary(grants, h)}`
    )
    .join(" · ")
}
