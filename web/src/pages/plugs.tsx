import { createContext, useContext, useState } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import {
  Fan,
  Gamepad2,
  House,
  Lightbulb,
  Lock,
  MapPin,
  Pause,
  Play,
  Plus,
  Power,
  ShieldCheck,
} from "lucide-react"
import type { DeviceView } from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import { BRAND } from "@/lib/brands"
import { deviceType } from "@/lib/device-icons"
import { errorText, kwh, relativeTime, watts } from "@/lib/format"
import { fieldText, traitOf } from "@/lib/generic-device"
import { lang, t, tn } from "@/lib/i18n"
import { minutesText, UsageIcon } from "@/lib/plug-usage"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { Board } from "@/components/overview/board"
import { useOverview } from "@/components/overview/context"
import { useHomeData } from "@/components/overview/home-data"
import { plugsLayout } from "@/components/overview/model"
import { PlugSheet } from "@/components/plug-sheet"
import { RoomTitle } from "@/components/room-title"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"

/** What the page shows: everything, or one kind of device. */
export type PlugFilter =
  "all" | "plugs" | "buttons" | "remotes" | "vacuums" | "fans"

const FilterContext = createContext<PlugFilter>("all")

/** Whether a block of the page shows under the filter chosen. */
function useShown(kind: Exclude<PlugFilter, "all">) {
  const f = useContext(FilterContext)
  return f === "all" || f === kind
}

export const isPlug = (d: DeviceView) => deviceType(d).id === "switch"
export const isButton = (d: DeviceView) => d.traits.includes("button@1")
export const isCodeRemote = (d: DeviceView) =>
  d.traits.includes("remote.codes@1")
export const isVacuum = (d: DeviceView) => d.traits.includes("vacuum@1")
export const isFan = (d: DeviceView) => d.traits.includes("fan@1")

const stateOf = (d: DeviceView) => (d.state ?? {}) as Record<string, unknown>
const isOn = (d: DeviceView) => d.available && stateOf(d).on === true
const powerOf = (d: DeviceView) => {
  const p = stateOf(d).power
  return typeof p === "number" ? Math.abs(p) : null
}
const measures = (d: DeviceView) =>
  d.traits.includes("energy.power@1") || d.traits.includes("energy.meter@1")
const brand = (d: DeviceView) => BRAND[d.source] ?? d.source
/** What « all off » switches off: those on, driven by this user, not kept on. */
const offable = (d: DeviceView) => isOn(d) && d.can_control && !d.keep_on

/** What each plug drew today (kWh), from the energy of the day. */
function useToday() {
  const { today } = useOverview()
  const by = new Map(
    (today?.totals.devices ?? []).map((x) => [
      x.device_id,
      Math.max(x.energy_in, x.energy_out),
    ])
  )
  return (d: DeviceView) => by.get(d.id) ?? null
}

/** Switches plugs on or off together ("Tout éteindre"). */
function useSwitchMany() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (input: { ids: number[]; on: boolean }) =>
      Promise.all(
        input.ids.map((id) =>
          api.act(id, "switch.relay", "set", { on: input.on })
        )
      ),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: ["devices"] })
      // A plug tells its power late after it switched: read again a little after.
      setTimeout(() => qc.invalidateQueries({ queryKey: ["devices"] }), 4_000)
    },
    onError: (e) => toast.error(errorText(e)),
  })
}

/** Switches one plug, asking first when it is kept on (a box, a freezer). */
export function useSwitchOne(d: DeviceView) {
  const many = useSwitchMany()
  const [asking, setAsking] = useState(false)
  const set = (on: boolean) =>
    !on && d.keep_on ? setAsking(true) : many.mutate({ ids: [d.id], on })
  const dialog = (
    <AlertDialog open={asking} onOpenChange={setAsking}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {t("Éteindre « {name} » ?", { name: d.name })}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {t(
              "Cette prise est réglée pour ne pas être éteinte (une box, un congélateur…)."
            )}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t("Annuler")}</AlertDialogCancel>
          <AlertDialogAction
            onClick={() => many.mutate({ ids: [d.id], on: false })}
          >
            {t("Éteindre")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
  return { set, pending: many.isPending, dialog }
}

function PlugCard({ d, today }: { d: DeviceView; today: number | null }) {
  const one = useSwitchOne(d)
  const [open, setOpen] = useState(false)
  const on = isOn(d)
  const power = powerOf(d)
  const badges = [
    d.usage === "light" && { icon: Lightbulb, text: t("Aussi dans Lumières") },
    d.keep_on && { icon: Lock, text: t("Ne pas éteindre") },
    d.auto_off && {
      icon: ShieldCheck,
      text: t("Arrêt après {time}", { time: minutesText(d.auto_off) }),
    },
  ].filter(Boolean) as { icon: typeof Lock; text: string }[]
  return (
    <>
      <Card
        className={cn(
          "cursor-pointer gap-2 rounded-3xl py-4 transition-colors hover:bg-muted/30",
          !d.available && "opacity-60",
          on && "ring-1 ring-primary/40"
        )}
        onClick={() => setOpen(true)}
      >
        <CardContent className="grid gap-2 px-4">
          <div className="flex items-start justify-between gap-3">
            <div className="flex min-w-0 items-center gap-3">
              <span
                className={cn(
                  "grid size-9 shrink-0 place-items-center rounded-xl",
                  on
                    ? "bg-primary/15 text-primary"
                    : "bg-muted text-muted-foreground"
                )}
              >
                <UsageIcon of={d} className="size-4" />
              </span>
              <div className="min-w-0">
                <button
                  type="button"
                  className="block max-w-full truncate text-left font-medium hover:underline"
                  onClick={(e) => {
                    e.stopPropagation()
                    setOpen(true)
                  }}
                >
                  {d.name}
                </button>
                <div className="truncate text-xs text-muted-foreground">
                  {brand(d)}
                </div>
              </div>
            </div>
            <div onClick={(e) => e.stopPropagation()}>
              <Switch
                checked={on}
                disabled={!d.available || !d.can_control || one.pending}
                loading={one.pending}
                onCheckedChange={one.set}
                aria-label={d.name}
              />
            </div>
          </div>
          <div className="flex items-baseline justify-between gap-2">
            <span className="tabular text-xl font-semibold">
              {!d.available
                ? t("Indisponible")
                : on
                  ? power !== null
                    ? watts(power)
                    : t("Allumée")
                  : t("Éteinte")}
            </span>
            <span className="text-xs text-muted-foreground">
              {measures(d)
                ? today !== null
                  ? t("{kwh} aujourd'hui", { kwh: kwh(today) })
                  : null
                : t("Ne mesure pas la consommation")}
            </span>
          </div>
          {badges.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {badges.map((b) => (
                <Badge key={b.text} variant="outline" className="gap-1">
                  <b.icon className="size-3" /> {b.text}
                </Badge>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
      <div onClick={(e) => e.stopPropagation()}>
        <PlugSheet
          d={d}
          today={today}
          open={open}
          onOpenChange={setOpen}
          onSwitch={one.set}
        />
      </div>
      {one.dialog}
    </>
  )
}

/** The favourite plugs: a switch each, on the overview. */
export function FavoritesBlock() {
  const { devices } = useOverview()
  const favorites = devices.filter(
    (d) => d.favorite && d.traits.includes("switch.relay@1")
  )
  if (!favorites.length) return null
  return (
    <Card className="h-full gap-3 rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Favoris")}</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
        {favorites.map((d) => (
          <FavoriteRow key={d.id} d={d} />
        ))}
      </CardContent>
    </Card>
  )
}

function FavoriteRow({ d }: { d: DeviceView }) {
  const one = useSwitchOne(d)
  const on = isOn(d)
  const power = powerOf(d)
  return (
    <div className="flex items-center gap-3 rounded-2xl bg-muted/40 px-3 py-2">
      <span
        className={cn(
          "grid size-8 shrink-0 place-items-center rounded-xl",
          on ? "bg-primary/15 text-primary" : "bg-muted text-muted-foreground"
        )}
      >
        <UsageIcon of={d} className="size-4" />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate text-sm font-medium">{d.name}</div>
        <div className="text-xs text-muted-foreground">
          {!d.available
            ? t("Indisponible")
            : on
              ? power !== null
                ? watts(power)
                : t("Allumée")
              : t("Éteinte")}
        </div>
      </div>
      <Switch
        checked={on}
        disabled={!d.available || !d.can_control || one.pending}
        loading={one.pending}
        onCheckedChange={one.set}
        aria-label={d.name}
      />
      {one.dialog}
    </div>
  )
}

/** The plugs together: how many are on, what they draw now and today, the biggest. */
export function PlugSummaryBlock() {
  const { devices } = useOverview()
  const today = useToday()
  if (!useShown("plugs")) return null
  const plugs = devices.filter(isPlug)
  if (!plugs.length) return null
  const on = plugs.filter(isOn)
  const now = plugs.reduce((s, d) => s + (isOn(d) ? (powerOf(d) ?? 0) : 0), 0)
  const measured = plugs.filter((d) => today(d) !== null)
  const total = measured.reduce((s, d) => s + (today(d) ?? 0), 0)
  const biggest = [...measured].sort(
    (a, b) => (today(b) ?? 0) - (today(a) ?? 0)
  )[0]
  const tile = (label: string, value: string, sub?: string | null) => (
    <div className="rounded-2xl bg-muted/50 px-4 py-3">
      <div className="text-xs text-muted-foreground">{label}</div>
      <div className="tabular truncate text-xl font-semibold">{value}</div>
      {sub && (
        <div className="truncate text-xs text-muted-foreground">{sub}</div>
      )}
    </div>
  )
  return (
    <Card className="h-full rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div className="grid gap-1.5">
          <CardTitle>
            {tn(
              on.length,
              "{n} allumée sur {total} · {power}",
              "{n} allumées sur {total} · {power}",
              { total: plugs.length, power: watts(now) }
            )}
          </CardTitle>
        </div>
        <Button asChild variant="outline" size="sm">
          <Link to="/energie">{t("Voir dans Énergie")}</Link>
        </Button>
      </CardHeader>
      <CardContent className="grid gap-3 sm:grid-cols-3">
        {tile(t("Maintenant"), watts(now))}
        {tile(
          t("Aujourd'hui"),
          measured.length ? kwh(total) : "–",
          measured.length
            ? tn(
                measured.length,
                "mesurés par {n} prise",
                "mesurés par {n} prises"
              )
            : plugs.some(measures)
              ? t("Pas encore de mesure aujourd'hui")
              : t("Aucune prise ne mesure sa consommation")
        )}
        {biggest &&
          tile(
            t("Plus gros poste"),
            biggest.name,
            t("{kwh} aujourd'hui", { kwh: kwh(today(biggest)) })
          )}
      </CardContent>
    </Card>
  )
}

/** The plugs of a room (`null`: without a room), and all off at once. */
export function PlugRoomBlock({ room }: { room: number | null }) {
  const { devices, rooms } = useOverview()
  const today = useToday()
  const many = useSwitchMany()
  if (!useShown("plugs")) return null
  const plugs = devices.filter((d) => isPlug(d) && d.room_id === room)
  if (!plugs.length) return null
  const on = plugs.filter(isOn)
  const drivable = plugs.filter(offable)
  return (
    <section className="grid gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-baseline gap-2">
          <RoomTitle room={rooms.find((r) => r.id === room) ?? null} />
          <span className="text-sm text-muted-foreground">
            {tn(
              on.length,
              "{n} allumée sur {total}",
              "{n} allumées sur {total}",
              {
                total: plugs.length,
              }
            )}
          </span>
        </div>
        <Button
          variant="ghost"
          size="sm"
          disabled={!drivable.length || many.isPending}
          onClick={() =>
            many.mutate({ ids: drivable.map((d) => d.id), on: false })
          }
        >
          <Power /> {t("Tout éteindre dans la pièce")}
        </Button>
      </div>
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {plugs.map((d) => (
          <PlugCard key={d.id} d={d} today={today(d)} />
        ))}
      </div>
    </section>
  )
}

const PRESS: Record<string, string> = {
  single: t("appui simple"),
  double: t("double appui"),
  long: t("appui long"),
}

/** The wireless buttons and remotes the automations listen to. */
export function PlugButtonsBlock() {
  const { devices, rooms } = useOverview()
  if (!useShown("buttons")) return null
  const buttons = devices.filter(isButton)
  if (!buttons.length) return null
  const roomName = (d: DeviceView) =>
    rooms.find((r) => r.id === d.room_id)?.name
  return (
    <section className="grid gap-3">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div>
          <h2 className="font-heading text-lg font-semibold">{t("Boutons")}</h2>
          <p className="text-sm text-muted-foreground">
            {t(
              "Télécommandes et interrupteurs sans fil · un appui déclenche un automatisme"
            )}
          </p>
        </div>
        <Button asChild variant="outline" size="sm">
          <Link to="/routines">
            <Plus /> {t("Nouvel automatisme sur un bouton")}
          </Link>
        </Button>
      </div>
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {buttons.map((d) => {
          const s = stateOf(d)
          const count = typeof s.buttons === "number" ? s.buttons : null
          const labels = Array.isArray(s.labels) ? (s.labels as string[]) : []
          const last = typeof s.last_button === "number" ? s.last_button : null
          const press =
            typeof s.last_press === "string" ? PRESS[s.last_press] : null
          const at = typeof s.last_at === "number" ? s.last_at : null
          const battery = typeof s.battery === "number" ? s.battery : null
          const what =
            last !== null
              ? (labels[last - 1] ?? t("bouton {n}", { n: last }))
              : press
          return (
            <Card
              key={d.id}
              className={cn(
                "gap-2 rounded-3xl py-4",
                !d.available && "opacity-60"
              )}
            >
              <CardContent className="grid gap-1.5 px-4">
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <div className="truncate font-medium">{d.name}</div>
                    <div className="truncate text-xs text-muted-foreground">
                      {[roomName(d), brand(d)].filter(Boolean).join(" · ")}
                    </div>
                  </div>
                  {battery !== null && (
                    <Badge variant="outline">
                      {t("Pile {n} %", { n: Math.round(battery) })}
                    </Badge>
                  )}
                </div>
                {count !== null && (
                  <div className="text-sm">
                    {tn(count, "{n} bouton", "{n} boutons")}
                  </div>
                )}
                <div className="text-xs text-muted-foreground">
                  {what
                    ? t("Dernier appui : {what} · {when}", {
                        what,
                        when: relativeTime(at),
                      })
                    : t("Pas encore d'appui")}
                </div>
              </CardContent>
            </Card>
          )
        })}
      </div>
    </section>
  )
}

/** One remote driven by codes: a press sends the code; what it drives tells nothing back. */
function CodeRemoteCard({ d, room }: { d: DeviceView; room?: string }) {
  const qc = useQueryClient()
  const press = useMutation({
    mutationFn: (button: string) =>
      api.act(d.id, "remote.codes", "press", { button }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const s = stateOf(d)
  const buttons = Array.isArray(s.buttons)
    ? s.buttons.filter((b): b is string => typeof b === "string")
    : []
  return (
    <Card
      className={cn("gap-3 rounded-3xl py-4", !d.available && "opacity-60")}
    >
      <CardContent className="grid gap-3 px-4">
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <div className="truncate font-medium">{d.name}</div>
            <div className="truncate text-xs text-muted-foreground">
              {[room, brand(d)].filter(Boolean).join(" · ")}
            </div>
          </div>
          <Badge variant="outline">
            {tn(buttons.length, "{n} bouton", "{n} boutons")}
          </Badge>
        </div>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
          {buttons.map((b) => (
            <Button
              key={b}
              variant="outline"
              className="h-10 min-w-0 rounded-xl px-2"
              disabled={!d.available || !d.can_control || press.isPending}
              onClick={() => press.mutate(b)}
              title={b}
            >
              <span className="truncate">{b}</span>
            </Button>
          ))}
        </div>
        <div className="text-xs text-muted-foreground">{t("État inconnu")}</div>
      </CardContent>
    </Card>
  )
}

/** The remotes Breezone sends codes with (infrared, radio). */
export function PlugRemotesBlock() {
  const { devices, rooms } = useOverview()
  if (!useShown("remotes")) return null
  const remotes = devices.filter(isCodeRemote)
  if (!remotes.length) return null
  return (
    <section className="grid gap-3">
      <div>
        <h2 className="font-heading text-lg font-semibold">
          {t("Télécommandes")}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t(
            "Codes infrarouges et radio envoyés par Breezone · un appui envoie le code ; les codes se gèrent dans Réglages › Modules"
          )}
        </p>
      </div>
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {remotes.map((d) => (
          <CodeRemoteCard
            key={d.id}
            d={d}
            room={rooms.find((r) => r.id === d.room_id)?.name}
          />
        ))}
      </div>
    </section>
  )
}

/** One robot vacuum: its state, start or pause, back to its dock, its suction power. */
function VacuumCard({ d, room }: { d: DeviceView; room?: string }) {
  const qc = useQueryClient()
  const catalog = useQuery({
    queryKey: ["traits"],
    queryFn: api.traits,
    staleTime: Infinity,
  })
  const trait = traitOf(catalog.data, "vacuum@1")
  const act = useMutation({
    mutationFn: (a: { action: string; params?: Record<string, unknown> }) =>
      api.act(d.id, "vacuum", a.action, a.params ?? {}),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const s = stateOf(d)
  const word = (name: string) => {
    const f = trait?.state.find((x) => x.name === name)
    return f ? fieldText(f, s[name]) : null
  }
  const actionWord = (a: string) =>
    trait?.actions.find((x) => x.name === a)?.label[lang()] ?? a
  const fan = trait?.actions
    .find((a) => a.name === "set")
    ?.params.find((p) => p.name === "fan_speed")
  const fanWord = (k: string) => fan?.value_labels?.[k]?.[lang()] ?? k
  const speeds = Array.isArray(s.fan_speeds)
    ? s.fan_speeds.filter((v): v is string => typeof v === "string")
    : []
  const battery = typeof s.battery === "number" ? s.battery : null
  const cleaning = s.status === "cleaning"
  const docked = s.status === "docked"
  const done = [word("area"), word("duration")].filter(Boolean).join(" · ")
  const disabled = !d.can_control || !d.available || act.isPending
  return (
    <Card
      className={cn("gap-3 rounded-3xl py-4", !d.available && "opacity-60")}
    >
      <CardContent className="grid gap-3 px-4">
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <div className="truncate font-medium">{d.name}</div>
            <div className="truncate text-xs text-muted-foreground">
              {[room, brand(d)].filter(Boolean).join(" · ")}
            </div>
          </div>
          {battery !== null && (
            <Badge variant="outline">{`${Math.round(battery)} %`}</Badge>
          )}
        </div>
        <div className="grid gap-0.5">
          <div
            className={cn(
              "text-sm font-medium",
              s.status === "error" && "text-destructive"
            )}
          >
            {[word("status"), s.status === "error" ? word("error") : null]
              .filter(Boolean)
              .join(" · ") || t("État inconnu")}
          </div>
          {done && (
            <div className="text-xs text-muted-foreground">
              {t("Dernier nettoyage : {what}", { what: done })}
            </div>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          <Button
            size="sm"
            disabled={disabled}
            onClick={() => act.mutate({ action: cleaning ? "pause" : "start" })}
          >
            {cleaning ? <Pause /> : <Play />}
            {actionWord(cleaning ? "pause" : "start")}
          </Button>
          <Button
            size="sm"
            variant="outline"
            disabled={disabled || docked}
            onClick={() => act.mutate({ action: "dock" })}
          >
            <House /> {actionWord("dock")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            disabled={disabled}
            onClick={() => act.mutate({ action: "locate" })}
          >
            <MapPin /> {actionWord("locate")}
          </Button>
        </div>
        {speeds.length > 0 && (
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            className="flex-wrap justify-start"
            value={typeof s.fan_speed === "string" ? s.fan_speed : ""}
            disabled={disabled}
            onValueChange={(v) =>
              v && act.mutate({ action: "set", params: { fan_speed: v } })
            }
            aria-label={fan?.label[lang()] ?? t("Puissance")}
          >
            {speeds.map((k) => (
              <ToggleGroupItem key={k} value={k}>
                {fanWord(k)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        )}
      </CardContent>
    </Card>
  )
}

/** The robot vacuums, for now on this page. */
export function PlugVacuumsBlock() {
  const { devices, rooms } = useOverview()
  if (!useShown("vacuums")) return null
  const vacuums = devices.filter(isVacuum)
  if (!vacuums.length) return null
  return (
    <section className="grid gap-3">
      <div>
        <h2 className="font-heading text-lg font-semibold">
          {t("Aspirateurs")}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t(
            "Aspirateurs robots · lancer, mettre en pause, renvoyer à la base"
          )}
        </p>
      </div>
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {vacuums.map((d) => (
          <VacuumCard
            key={d.id}
            d={d}
            room={rooms.find((r) => r.id === d.room_id)?.name}
          />
        ))}
      </div>
    </section>
  )
}

/** One fan: on and off, its speed, its modes, rocking and the direction of its blades. */
function FanCard({ d, room }: { d: DeviceView; room?: string }) {
  const qc = useQueryClient()
  const catalog = useQuery({
    queryKey: ["traits"],
    queryFn: api.traits,
    staleTime: Infinity,
  })
  const trait = traitOf(catalog.data, "fan@1")
  const [draft, setDraft] = useState<number | null>(null)
  const set = useMutation({
    mutationFn: (params: Record<string, unknown>) =>
      api.act(d.id, "fan", "set", params),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
    onSettled: () => setDraft(null),
  })
  const s = stateOf(d)
  const on = s.on === true
  const speed = typeof s.speed === "number" ? s.speed : null
  const presets = Array.isArray(s.presets)
    ? s.presets.filter((v): v is string => typeof v === "string")
    : []
  const direction = trait?.state.find((f) => f.name === "direction")
  const dirWord = (k: string) => direction?.value_labels?.[k]?.[lang()] ?? k
  const disabled = !d.can_control || !d.available || set.isPending
  const status = !d.available
    ? t("Indisponible")
    : [
        on ? t("En marche") : t("Arrêté"),
        on && speed !== null ? `${speed} %` : null,
        on && typeof s.preset === "string" ? s.preset : null,
      ]
        .filter(Boolean)
        .join(" · ")
  return (
    <Card
      className={cn("gap-3 rounded-3xl py-4", !d.available && "opacity-60")}
    >
      <CardContent className="grid gap-3 px-4">
        <div className="flex items-start justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2.5">
            <span
              className={cn(
                "grid size-9 shrink-0 place-items-center rounded-xl",
                on
                  ? "bg-primary/15 text-primary"
                  : "bg-muted text-muted-foreground"
              )}
            >
              <Fan
                className={cn(
                  "size-4.5",
                  on && "animate-spin [animation-duration:3s]"
                )}
              />
            </span>
            <div className="min-w-0">
              <div className="truncate font-medium">{d.name}</div>
              <div className="truncate text-xs text-muted-foreground">
                {[room, brand(d)].filter(Boolean).join(" · ")}
              </div>
            </div>
          </div>
          <Switch
            checked={on}
            disabled={disabled}
            loading={set.isPending}
            onCheckedChange={(v) => set.mutate({ on: v })}
            aria-label={d.name}
          />
        </div>
        <div className="text-xs text-muted-foreground">{status}</div>
        {speed !== null && (
          <Slider
            min={1}
            max={100}
            step={1}
            value={[draft ?? Math.max(speed, 1)]}
            disabled={disabled}
            onValueChange={([v]) => setDraft(v)}
            onValueCommit={([v]) => set.mutate({ speed: v })}
            aria-label={t("Vitesse de {name}", { name: d.name })}
          />
        )}
        {presets.length > 0 && (
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            className="flex-wrap justify-start"
            value={on && typeof s.preset === "string" ? s.preset : ""}
            disabled={disabled}
            onValueChange={(v) => v && set.mutate({ preset: v })}
            aria-label={t("Mode")}
          >
            {presets.map((k) => (
              <ToggleGroupItem key={k} value={k}>
                {k}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        )}
        {(typeof s.oscillating === "boolean" ||
          typeof s.direction === "string") && (
          <div className="flex flex-wrap items-center justify-between gap-2">
            {typeof s.oscillating === "boolean" && (
              <label className="flex items-center gap-2 text-sm">
                <Switch
                  checked={s.oscillating}
                  disabled={disabled}
                  onCheckedChange={(v) => set.mutate({ oscillating: v })}
                />
                {t("Oscillation")}
              </label>
            )}
            {typeof s.direction === "string" && (
              <ToggleGroup
                type="single"
                variant="outline"
                size="sm"
                value={s.direction}
                disabled={disabled}
                onValueChange={(v) => v && set.mutate({ direction: v })}
                aria-label={direction?.label[lang()] ?? t("Sens")}
              >
                {["forward", "reverse"].map((k) => (
                  <ToggleGroupItem key={k} value={k}>
                    {dirWord(k)}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            )}
          </div>
        )}
      </CardContent>
    </Card>
  )
}

/** The fans and air purifiers, on this page. */
export function PlugFansBlock() {
  const { devices, rooms } = useOverview()
  if (!useShown("fans")) return null
  const fans = devices.filter(isFan)
  if (!fans.length) return null
  return (
    <section className="grid gap-3">
      <div>
        <h2 className="font-heading text-lg font-semibold">
          {t("Ventilateurs")}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t("Ventilateurs et purificateurs · marche, vitesse, modes")}
        </p>
      </div>
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {fans.map((d) => (
          <FanCard
            key={d.id}
            d={d}
            room={rooms.find((r) => r.id === d.room_id)?.name}
          />
        ))}
      </div>
    </section>
  )
}

export function PlugsPage() {
  const admin = currentUser()?.role === "admin"
  // Read more often than the other pages: a plug switched from its own app shows soon.
  useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: 5_000,
  })
  const home = useHomeData()
  const [filter, setFilter] = useState<PlugFilter>("all")
  const many = useSwitchMany()
  const devices = home.page.devices
  const plugs = devices.filter(isPlug)
  const buttons = devices.filter(isButton)
  const remotes = devices.filter(isCodeRemote)
  const vacuums = devices.filter(isVacuum)
  const fans = devices.filter(isFan)
  const lit = plugs.filter(offable)
  const title = t("Prises et télécommandes")

  if (home.loading)
    return (
      <>
        <PageHeader title={title} />
        <Skeleton className="h-72 w-full rounded-3xl" />
      </>
    )
  if (
    !plugs.length &&
    !buttons.length &&
    !remotes.length &&
    !vacuums.length &&
    !fans.length
  )
    return (
      <>
        <PageHeader title={title} />
        <Card className="rounded-3xl">
          <CardContent className="flex flex-col items-center gap-3 py-12 text-center">
            <span className="grid size-12 place-items-center rounded-2xl bg-primary/15 text-primary">
              <Gamepad2 className="size-6" />
            </span>
            <div className="font-heading text-lg font-semibold">
              {t("Aucune prise ni télécommande")}
            </div>
            <p className="max-w-md text-sm text-muted-foreground">
              {t(
                "Ajoutez vos prises, boutons et télécommandes dans Réglages › Modules : la recherche réseau trouve la plupart d'entre eux."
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
      </>
    )
  const kinds: [PlugFilter, string, number][] = [
    ["plugs", t("Prises"), plugs.length],
    ["buttons", t("Boutons"), buttons.length],
    ["remotes", t("Télécommandes"), remotes.length],
    ["vacuums", t("Aspirateurs"), vacuums.length],
    ["fans", t("Ventilateurs"), fans.length],
  ]
  return (
    <FilterContext.Provider value={filter}>
      <Board
        page="plugs"
        title={title}
        description={[
          [
            plugs.length
              ? tn(plugs.length, "{n} prise ou relais", "{n} prises et relais")
              : null,
            buttons.length
              ? tn(buttons.length, "{n} bouton", "{n} boutons")
              : null,
            remotes.length
              ? tn(remotes.length, "{n} télécommande", "{n} télécommandes")
              : null,
            vacuums.length
              ? tn(vacuums.length, "{n} aspirateur", "{n} aspirateurs")
              : null,
            fans.length
              ? tn(fans.length, "{n} ventilateur", "{n} ventilateurs")
              : null,
          ]
            .filter(Boolean)
            .join(" · "),
        ]}
        data={home.page}
        generated={plugsLayout(home.page.rooms, plugs)}
        actions={() => (
          <>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={filter}
              onValueChange={(v) => v && setFilter(v as PlugFilter)}
              aria-label={t("Type")}
            >
              <ToggleGroupItem value="all">{t("Tout")}</ToggleGroupItem>
              {kinds
                .filter(([, , n]) => n > 0)
                .map(([k, label]) => (
                  <ToggleGroupItem key={k} value={k}>
                    {label}
                  </ToggleGroupItem>
                ))}
            </ToggleGroup>
            {plugs.length > 0 && (
              <Button
                variant="outline"
                size="sm"
                disabled={many.isPending || lit.length === 0}
                onClick={() =>
                  many.mutate({ ids: lit.map((d) => d.id), on: false })
                }
              >
                <Power /> {t("Tout éteindre")}
              </Button>
            )}
          </>
        )}
      />
    </FilterContext.Provider>
  )
}
