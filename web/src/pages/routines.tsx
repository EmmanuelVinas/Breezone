import { useState, type ReactNode } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  CalendarClock,
  ChevronDown,
  ChevronUp,
  Hourglass,
  Lightbulb,
  Pencil,
  Play,
  Plus,
  Sparkles,
  Trash2,
} from "lucide-react"
import { toast } from "sonner"
import type {
  Action,
  Automation,
  DeviceAction,
  DeviceView,
  Installation,
  Mode,
  Routine,
  RoutineAction,
  RoutineInput,
  Timer,
  TraitInfo,
} from "@/lib/api"
import { api, currentUser, isDeviceAction } from "@/lib/api"
import { MODE_LABEL, relativeTime } from "@/lib/format"
import { TYPES } from "@/lib/device-icons"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import {
  describeLight,
  isLightSet,
  LightSetting,
} from "@/components/light-action"
import {
  useChosenInstallations,
  useGoesWithChosen,
} from "@/lib/selected-installation"
import { AirzoneSchedulesSection } from "@/components/airzone-schedules"
import { AgendaTimeline } from "@/components/agenda-timeline"
import {
  AirzoneRoutinesSection,
  startableScenes,
  TimersSection,
} from "@/components/timers"
import {
  sceneSchedules,
  SceneFixedDialog,
  SceneLaterDialog,
  ScenePills,
} from "@/components/scene-later"
import {
  AutomationsSection,
  describeDeviceAction,
  deviceStep,
  deviceTargets,
  drivableDevices,
  groupMembers,
  groupStep,
  homeOf,
  Pick,
  StepActionEditor,
  type Option,
} from "@/components/automations"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Skeleton } from "@/components/ui/skeleton"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { t, tn } from "@/lib/i18n"

type ZoneOption = {
  key: string
  label: string
  installation_id: number
  system_id: number
  zone_id: number
}

function zoneOptions(installations: Installation[]): ZoneOption[] {
  return installations.flatMap((i) =>
    i.zones.map((z) => ({
      key: `${i.id}-${z.system_id}-${z.zone_id}`,
      label: `${installations.length > 1 ? `${i.name} · ` : ""}${z.group ? `${z.group} · ` : ""}${z.name}`,
      installation_id: i.id,
      system_id: z.system_id,
      zone_id: z.zone_id,
    }))
  )
}

const CLIMATE = TYPES.find((x) => x.id === "climate")!

/** What an action may drive: the zones first (all of them, then each), then the groups and the
 * devices of the modules, by type. */
function routineTargets(
  zones: ZoneOption[],
  devices: DeviceView[],
  traits: TraitInfo[]
): Option[] {
  const all: Option[] =
    zones.length > 1
      ? [
          [
            "zones:all",
            t("{type} · toutes les zones ({n})", {
              type: CLIMATE.label,
              n: zones.length,
            }),
            CLIMATE,
          ],
        ]
      : []
  return [
    ...all,
    ...zones.map((z): Option => [`zone:${z.key}`, z.label, CLIMATE]),
    ...deviceTargets(homeOf({ devices, traits })),
  ]
}

const targetKey = (a: RoutineAction) =>
  isDeviceAction(a)
    ? `device:${a.device_id}`
    : `zone:${a.installation_id}-${a.system_id}-${a.zone_id}`

/** The actions a target chosen gives, in place of `before` (its delay kept; a zone keeps the
 * setting of the zone before it, a light that of the light before it). A group or all the zones
 * give one action each. */
function actionsFor(
  key: string,
  before: RoutineAction | undefined,
  zones: ZoneOption[],
  devices: DeviceView[],
  traits: TraitInfo[]
): RoutineAction[] {
  const delay_minutes = before?.delay_minutes
  const zone = (o: ZoneOption): Action => ({
    ...(before && !isDeviceAction(before) ? before : { on: true }),
    installation_id: o.installation_id,
    system_id: o.system_id,
    zone_id: o.zone_id,
    delay_minutes,
  })
  const [kind, id, room] = key.split(":")
  if (kind === "zones") return zones.map(zone)
  if (kind === "zone") {
    const o = zones.find((z) => z.key === id)
    return o ? [zone(o)] : []
  }
  const home = homeOf({ devices, traits })
  if (kind === "group") {
    const g = groupStep(home, id, room ? Number(room) : null)
    if (g?.kind !== "group") return []
    return groupMembers(home, g).map((d): DeviceAction => ({
      device_id: d.id,
      trait: g.trait,
      action: g.action,
      params: g.params,
      delay_minutes,
    }))
  }
  const d = devices.find((x) => x.id === Number(id))
  const s = d && deviceStep(home, d)
  if (s?.kind !== "device") return []
  const light = before && isDeviceAction(before) && isLightSet(before)
  return [
    {
      device_id: s.device_id,
      trait: s.trait,
      action: s.action,
      params: light && isLightSet(s) ? before.params : s.params,
      delay_minutes,
      ...(light && isLightSet(s)
        ? { for_ms: before.for_ms, then: before.then }
        : {}),
    },
  ]
}

/** The zone or device of an action, among all it may drive. */
function TargetPick({
  action,
  targets,
  onPick,
}: {
  action: RoutineAction
  targets: Option[]
  onPick: (key: string) => void
}) {
  const key = targetKey(action)
  const options: Option[] = targets.some(([k]) => k === key)
    ? targets
    : [
        [
          key,
          isDeviceAction(action)
            ? t("Appareil indisponible")
            : t("Zone {id}", { id: action.zone_id }),
        ],
        ...targets,
      ]
  return (
    <Pick
      value={key}
      onChange={onPick}
      options={options}
      className="w-full lg:w-64"
    />
  )
}

/** The devices of the home and the catalog of their traits, to show and edit device actions. */
type Home = {
  devices: DeviceView[]
  traits: TraitInfo[]
  /** The device goes with the installation chosen. */
  goes: (d: DeviceView) => boolean
}

/** The devices a scene may drive: the zones, and the devices of the modules of this server (those
 * another server shares with it among them), whatever installation is chosen. */
function useHome(): Home {
  const goes = useGoesWithChosen()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const traits = useQuery({
    queryKey: ["traits"],
    queryFn: api.traits,
    staleTime: Infinity,
  })
  return { devices: devices.data ?? [], traits: traits.data ?? [], goes }
}

function describeAction(a: RoutineAction, options: ZoneOption[], home: Home) {
  const delay = a.delay_minutes
    ? ` (${DELAYS.find(([m]) => m === a.delay_minutes)?.[1].toLowerCase() ?? t("après {n} min", { n: a.delay_minutes })})`
    : ""
  if (isDeviceAction(a)) return describeDeviceAction(home, a) + delay
  const zone =
    options.find(
      (o) => o.key === `${a.installation_id}-${a.system_id}-${a.zone_id}`
    )?.label ?? t("Zone {id}", { id: a.zone_id })
  const parts = []
  if (a.on !== undefined) parts.push(a.on ? t("allumer") : t("éteindre"))
  if (a.setpoint !== undefined) parts.push(`${a.setpoint}°`)
  if (a.mode) parts.push(MODE_LABEL[a.mode].toLowerCase())
  return t("{zone} : {actions}", { zone, actions: parts.join(", ") }) + delay
}

/** A user may change a routine when they may drive all it drives: the devices of the modules
 * are for administrators (as on the server). */
function editableBy(
  r: { actions: RoutineAction[] },
  editable: Set<number>,
  home: Home
) {
  const admin = currentUser()?.role === "admin"
  return r.actions.every((a) => {
    if (!isDeviceAction(a)) return editable.has(a.installation_id)
    const inst = home.devices.find((d) => d.id === a.device_id)?.installation_id
    return inst == null ? admin : editable.has(inst)
  })
}

/** The devices of the modules a scene of the installation chosen can drive (administrators). */
function moduleDevices(home: Home) {
  if (currentUser()?.role !== "admin") return []
  return drivableDevices({
    devices: home.devices.filter(
      (d) => d.installation_id === null && home.goes(d)
    ),
    traits: home.traits,
  })
}

type Draft = {
  name: string
  actions: RoutineAction[]
}

function toDraft(r?: Routine): Draft {
  return { name: r?.name ?? "", actions: r?.actions ?? [] }
}

/** When an action of a routine runs, after the routine starts. */
export const DELAYS: [number, string][] = [
  [0, t("Tout de suite")],
  [15, t("Après {n} min", { n: 15 })],
  [30, t("Après {n} min", { n: 30 })],
  [60, t("Après {h} h", { h: 1 })],
  [120, t("Après {h} h", { h: 2 })],
  [240, t("Après {h} h", { h: 4 })],
  [480, t("Après {h} h", { h: 8 })],
]

function ActionRow({
  action,
  picker,
  onChange,
  onRemove,
}: {
  action: Action
  picker: ReactNode
  onChange: (a: Action) => void
  onRemove: () => void
}) {
  return (
    <div className="grid gap-2 rounded-2xl border bg-muted/30 p-3 lg:grid-cols-[minmax(12rem,1fr)_auto_auto_auto_auto_auto] lg:items-center">
      {picker}
      <Select
        value={action.on === undefined ? "keep" : action.on ? "on" : "off"}
        onValueChange={(v) =>
          onChange({ ...action, on: v === "keep" ? undefined : v === "on" })
        }
      >
        <SelectTrigger className="w-full lg:w-32">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="keep">{t("Allumage inchangé")}</SelectItem>
          <SelectItem value="on">{t("Allumer")}</SelectItem>
          <SelectItem value="off">{t("Éteindre")}</SelectItem>
        </SelectContent>
      </Select>
      <Input
        type="number"
        step="0.5"
        min={15}
        max={30}
        placeholder={t("Consigne °")}
        className="sm:w-28"
        value={action.setpoint ?? ""}
        onChange={(e) =>
          onChange({
            ...action,
            setpoint:
              e.target.value === "" ? undefined : Number(e.target.value),
          })
        }
      />
      <Select
        value={action.mode ?? "keep"}
        onValueChange={(v) =>
          onChange({ ...action, mode: v === "keep" ? undefined : (v as Mode) })
        }
      >
        <SelectTrigger className="w-full lg:w-32">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="keep">{t("Mode inchangé")}</SelectItem>
          {(Object.keys(MODE_LABEL) as Mode[]).map((m) => (
            <SelectItem key={m} value={m}>
              {MODE_LABEL[m]}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <DelayPick
        value={action.delay_minutes}
        onChange={(delay_minutes) => onChange({ ...action, delay_minutes })}
      />
      <RemoveAction onClick={onRemove} />
    </div>
  )
}

function DelayPick({
  value,
  onChange,
}: {
  value?: number | null
  onChange: (minutes: number | null) => void
}) {
  return (
    <Select
      value={String(value ?? 0)}
      onValueChange={(v) => onChange(Number(v) || null)}
    >
      <SelectTrigger className="w-full lg:w-36" aria-label={t("Quand")}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {DELAYS.map(([m, label]) => (
          <SelectItem key={m} value={String(m)}>
            {label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

function RemoveAction({ onClick }: { onClick: () => void }) {
  return (
    <Button
      variant="ghost"
      size="icon"
      onClick={onClick}
      aria-label={t("Retirer")}
    >
      <Trash2 />
    </Button>
  )
}

/** An action of a scene on a device of a module: the device, its action, when. A light shows its
 * whole setting while open, a line saying it otherwise. */
function DeviceActionRow({
  action,
  home,
  picker,
  open,
  onOpen,
  onChange,
  onRemove,
}: {
  action: DeviceAction
  home: Home
  picker: ReactNode
  open: boolean
  onOpen: (open: boolean) => void
  onChange: (a: DeviceAction) => void
  onRemove: () => void
}) {
  const light = isLightSet(action)
  const device = home.devices.find((d) => d.id === action.device_id)
  const tail = (
    <div className="ml-auto flex items-center gap-2">
      <DelayPick
        value={action.delay_minutes}
        onChange={(delay_minutes) => onChange({ ...action, delay_minutes })}
      />
      {light && (
        <Button
          variant="ghost"
          size="icon"
          onClick={() => onOpen(!open)}
          aria-expanded={open}
          aria-label={open ? t("Replier") : t("Régler")}
        >
          {open ? <ChevronUp /> : <ChevronDown />}
        </Button>
      )}
      <RemoveAction onClick={onRemove} />
    </div>
  )
  if (light && !open)
    return (
      <div className="flex flex-wrap items-center gap-2 rounded-2xl border bg-muted/30 p-3">
        <button
          type="button"
          onClick={() => onOpen(true)}
          className="flex min-w-0 flex-1 items-center gap-2 text-left text-sm"
        >
          <Lightbulb
            className="size-4 shrink-0 text-muted-foreground"
            aria-hidden
          />
          {typeof action.params.color === "string" &&
            action.params.on !== false && (
              <span
                className="size-3.5 shrink-0 rounded-full"
                style={{ background: action.params.color }}
                aria-hidden
              />
            )}
          <span className="truncate">
            <b>{device?.name ?? t("Appareil indisponible")}</b>
            <span className="text-muted-foreground">
              {" "}
              · {describeLight(action)}
            </span>
          </span>
        </button>
        {tail}
      </div>
    )
  return (
    <div
      className={cn(
        "grid gap-3 rounded-2xl border bg-muted/30 p-3",
        light && "border-primary/50"
      )}
    >
      <div className="flex flex-wrap items-center gap-2">
        {picker}
        {!light && (
          <StepActionEditor
            home={homeOf({ devices: moduleDevices(home), traits: home.traits })}
            step={{
              kind: "device",
              device_id: action.device_id,
              trait: action.trait,
              action: action.action,
              params: action.params,
            }}
            onChange={(s) =>
              s.kind === "device" &&
              onChange({
                ...action,
                trait: s.trait,
                action: s.action,
                params: s.params,
                ...(isLightSet(s) ? {} : { for_ms: null, then: null }),
              })
            }
          />
        )}
        {tail}
      </div>
      {light && (
        <LightSetting device={device} action={action} onChange={onChange} />
      )}
    </div>
  )
}

function RoutineEditor({
  routine,
  open,
  onOpenChange,
}: {
  routine?: Routine
  open: boolean
  onOpenChange: (o: boolean) => void
}) {
  const qc = useQueryClient()
  const { installations } = useChosenInstallations()
  const options = zoneOptions(
    installations
      .filter((i) => i.controllable && i.rights.routines)
      .map((i) => ({ ...i, zones: i.zones.filter((z) => z.controllable) }))
  )
  const home = useHome()
  const devices = moduleDevices(home)
  const [draft, setDraft] = useState<Draft>(() => toDraft(routine))
  // The light whose setting is open (one at a time).
  const [opened, setOpened] = useState<number | null>(null)
  const set = (patch: Partial<Draft>) => setDraft((d) => ({ ...d, ...patch }))
  const targets = routineTargets(options, devices, home.traits)
  const add = () => {
    const first = targets.find(
      ([k]) => k.startsWith("zone:") || k.startsWith("device:")
    )
    const list = first
      ? actionsFor(first[0], undefined, options, devices, home.traits)
      : []
    if (!list.length) return
    const added = list[0]
    if (isDeviceAction(added) && isLightSet(added))
      setOpened(draft.actions.length)
    set({ actions: [...draft.actions, ...list] })
  }

  const save = useMutation({
    mutationFn: () => {
      const input: RoutineInput = {
        name: draft.name,
        enabled: true,
        actions: draft.actions,
      }
      return routine
        ? api.updateRoutine(routine.id, input)
        : api.createRoutine(input)
    },
    onSuccess: () => {
      toast.success(routine ? t("Scène modifiée") : t("Scène créée"))
      qc.invalidateQueries({ queryKey: ["routines"] })
      onOpenChange(false)
    },
    onError: (e) => toast.error(e instanceof Error ? e.message : String(e)),
  })

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90svh] overflow-x-hidden overflow-y-auto sm:max-w-[min(68rem,95vw)]">
        <DialogHeader>
          <DialogTitle>
            {routine ? t("Modifier la scène") : t("Nouvelle scène")}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Lancée à la demande et exécutée par le serveur Breezone. Chaque action peut attendre (« après 2 h »). Pour une heure fixe, créez une programmation."
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-5">
          <div className="grid gap-2">
            <Label htmlFor="rn">{t("Nom")}</Label>
            <Input
              id="rn"
              value={draft.name}
              placeholder={t("ex. Je pars")}
              onChange={(e) => set({ name: e.target.value })}
            />
          </div>
          <div className="grid gap-2">
            <div className="flex items-center justify-between">
              <Label>{t("Actions")}</Label>
              {targets.length > 0 && (
                <Button size="sm" variant="outline" onClick={add}>
                  <Plus /> {t("Appareil")}
                </Button>
              )}
            </div>
            {draft.actions.length === 0 && (
              <p className="text-sm text-muted-foreground">
                {t("Ajoutez au moins un appareil à piloter.")}
              </p>
            )}
            {draft.actions.map((a, i) => {
              const change = (next: RoutineAction) =>
                set({
                  actions: draft.actions.map((x, j) => (j === i ? next : x)),
                })
              const picker = (
                <TargetPick
                  action={a}
                  targets={targets}
                  onPick={(k) => {
                    const list = actionsFor(k, a, options, devices, home.traits)
                    if (!list.length) return
                    setOpened(null)
                    set({
                      actions: [
                        ...draft.actions.slice(0, i),
                        ...list,
                        ...draft.actions.slice(i + 1),
                      ],
                    })
                  }}
                />
              )
              const remove = () => {
                setOpened((o) =>
                  o === i ? null : o !== null && o > i ? o - 1 : o
                )
                set({ actions: draft.actions.filter((_, j) => j !== i) })
              }
              return isDeviceAction(a) ? (
                <DeviceActionRow
                  key={i}
                  action={a}
                  home={home}
                  picker={picker}
                  open={opened === i}
                  onOpen={(o) => setOpened(o ? i : null)}
                  onChange={change}
                  onRemove={remove}
                />
              ) : (
                <ActionRow
                  key={i}
                  action={a}
                  picker={picker}
                  onChange={change}
                  onRemove={remove}
                />
              )
            })}
          </div>
        </div>
        <DialogFooter>
          <Button
            onClick={() => save.mutate()}
            disabled={
              save.isPending || !draft.name.trim() || draft.actions.length === 0
            }
          >
            {t("Enregistrer")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function RoutineCard({
  routine,
  options,
  home,
  onEdit,
  timers,
  schedules,
  canStart,
}: {
  routine: Routine
  options: ZoneOption[]
  home: Home
  /** Absent when the user may not change routines. */
  onEdit?: () => void
  /** Its timers waiting. */
  timers: Timer[]
  /** The automations starting it at a time or with the sun. */
  schedules: Automation[]
  /** The user may start it later (they may drive all it drives). */
  canStart: boolean
}) {
  const qc = useQueryClient()
  const [later, setLater] = useState(false)
  const [fixed, setFixed] = useState(false)
  const run = useMutation({
    mutationFn: () => api.runRoutine(routine.id),
    onSuccess: (r) => {
      const failed = r.results.filter((x) => !x.ok).length
      if (failed)
        toast.warning(
          t("« {name} » : {failed} action(s) en échec", {
            name: routine.name,
            failed,
          })
        )
      else toast.success(t("« {name} » exécutée", { name: routine.name }))
    },
    onError: (e) => toast.error(e instanceof Error ? e.message : String(e)),
  })
  const remove = useMutation({
    mutationFn: () => api.deleteRoutine(routine.id),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["routines"] }),
  })

  return (
    <Card className="rounded-3xl">
      <CardContent className="flex flex-col gap-4">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <Sparkles className="size-4 text-fan" />
              <h3 className="truncate font-semibold">{routine.name}</h3>
            </div>
            <p className="mt-1 text-sm text-muted-foreground">
              {tn(routine.actions.length, "{n} action", "{n} actions")}
              {routine.actions.some((a) => a.delay_minutes)
                ? t(" · dont certaines différées")
                : ""}
            </p>
          </div>
        </div>
        <ul className="space-y-1 text-sm">
          {routine.actions.slice(0, 4).map((a, i) => (
            <li key={i} className="truncate text-muted-foreground">
              · {describeAction(a, options, home)}
            </li>
          ))}
          {routine.actions.length > 4 && (
            <li className="text-muted-foreground">
              ·{" "}
              {tn(routine.actions.length - 4, "et {n} autre", "et {n} autres")}
            </li>
          )}
        </ul>
        <ScenePills timers={timers} schedules={schedules} />
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap gap-2 text-xs text-muted-foreground">
            {routine.last_run_at && (
              <span>
                {t("Dernière : {when}", {
                  when: relativeTime(routine.last_run_at),
                })}
              </span>
            )}
          </div>
          <div className="flex gap-1">
            <Button
              size="sm"
              variant="ghost"
              onClick={() => run.mutate()}
              disabled={run.isPending}
            >
              <Play /> {t("Lancer")}
            </Button>
            {canStart && (
              <Button
                size="icon"
                variant="ghost"
                onClick={() => setLater(true)}
                aria-label={t("Lancer plus tard")}
                title={t("Lancer plus tard")}
              >
                <Hourglass />
              </Button>
            )}
            {canStart && onEdit && (
              <Button
                size="icon"
                variant="ghost"
                onClick={() => setFixed(true)}
                aria-label={t("Lancer à heure fixe")}
                title={t("Lancer à heure fixe")}
              >
                <CalendarClock />
              </Button>
            )}
            {onEdit && (
              <Button
                size="icon"
                variant="ghost"
                onClick={onEdit}
                aria-label={t("Modifier")}
              >
                <Pencil />
              </Button>
            )}
            {onEdit && (
              <AlertDialog>
                <AlertDialogTrigger asChild>
                  <Button
                    size="icon"
                    variant="ghost"
                    aria-label={t("Supprimer")}
                  >
                    <Trash2 />
                  </Button>
                </AlertDialogTrigger>
                <AlertDialogContent>
                  <AlertDialogHeader>
                    <AlertDialogTitle>
                      {t("Supprimer « {name} » ?", { name: routine.name })}
                    </AlertDialogTitle>
                    <AlertDialogDescription>
                      {t("Cette scène ne pourra plus être lancée.")}
                    </AlertDialogDescription>
                  </AlertDialogHeader>
                  <AlertDialogFooter>
                    <AlertDialogCancel>{t("Annuler")}</AlertDialogCancel>
                    <AlertDialogAction onClick={() => remove.mutate()}>
                      {t("Supprimer")}
                    </AlertDialogAction>
                  </AlertDialogFooter>
                </AlertDialogContent>
              </AlertDialog>
            )}
          </div>
        </div>
        {later && (
          <SceneLaterDialog scene={routine} open onOpenChange={setLater} />
        )}
        {fixed && (
          <SceneFixedDialog scene={routine} open onOpenChange={setFixed} />
        )}
      </CardContent>
    </Card>
  )
}

function BreezoneRoutines({
  title,
  description,
  empty,
}: {
  title: string
  description: string
  empty: string
}) {
  const routines = useQuery({ queryKey: ["routines"], queryFn: api.routines })
  const timers = useQuery({
    queryKey: ["timers"],
    queryFn: api.timers,
    refetchInterval: 30_000,
  })
  const automations = useQuery({
    queryKey: ["automations"],
    queryFn: api.automations,
  })
  const { installations, ids } = useChosenInstallations()
  const options = zoneOptions(installations)
  // Installations whose routines this user may change.
  const editable = new Set(
    installations
      .filter((i) => i.controllable && i.rights.routines)
      .map((i) => i.id)
  )
  const home = useHome()
  const canEdit = (r: Routine) => editableBy(r, editable, home)
  const [editing, setEditing] = useState<{
    routine?: Routine
    nonce: number
  } | null>(null)
  // The scenes of the installation chosen: those that act on its zones or its devices.
  const list = (routines.data ?? []).filter(
    (r) =>
      r.actions.length === 0 ||
      r.actions.some((a) =>
        isDeviceAction(a)
          ? home.devices.some((d) => d.id === a.device_id && home.goes(d))
          : ids.has(a.installation_id)
      )
  )
  const canCreate = options.length > 0 || moduleDevices(home).length > 0
  const startable = new Set(
    startableScenes(routines.data ?? [], home.devices, installations).map(
      (r) => r.id
    )
  )
  return (
    <section className="grid gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold">{title}</h2>
          <p className="text-sm text-muted-foreground">{description}</p>
        </div>
        {(editable.size > 0 || canCreate) && (
          <Button
            onClick={() => setEditing({ nonce: Date.now() })}
            disabled={!canCreate}
          >
            <Plus /> {t("Nouvelle")}
          </Button>
        )}
      </div>
      {routines.isLoading ? (
        <div className="grid gap-4 md:grid-cols-2">
          <Skeleton className="h-40 rounded-3xl" />
          <Skeleton className="h-40 rounded-3xl" />
        </div>
      ) : list.length ? (
        <div className="grid gap-4 md:grid-cols-2">
          {list.map((r) => (
            <RoutineCard
              key={r.id}
              routine={r}
              options={options}
              home={home}
              timers={(timers.data ?? []).filter(
                (x) => x.target.kind === "scene" && x.target.routine_id === r.id
              )}
              schedules={sceneSchedules(r, automations.data ?? [])}
              canStart={startable.has(r.id)}
              onEdit={
                canEdit(r)
                  ? () => setEditing({ routine: r, nonce: Date.now() })
                  : undefined
              }
            />
          ))}
        </div>
      ) : (
        <p className="rounded-3xl border border-dashed p-6 text-center text-sm text-muted-foreground">
          {empty}
        </p>
      )}
      {editing && (
        <RoutineEditor
          key={editing.nonce}
          routine={editing.routine}
          open
          onOpenChange={(o) => !o && setEditing(null)}
        />
      )}
    </section>
  )
}

/** What runs by itself: the fixed-time schedules of the Airzone app, and Breezone's automations. */
export function SchedulesPage() {
  return (
    <>
      <PageHeader
        title={t("Programmations")}
        description={t(
          "Ce qui se déclenche tout seul : à une heure, au soleil ou quand quelque chose se produit (automatismes de Breezone, pour tous les appareils et les scènes), et le planning de la climatisation enregistré chez Airzone."
        )}
      />
      <div className="grid gap-10">
        <AgendaTimeline />
        <AutomationsSection />
        <AirzoneSchedulesSection />
      </div>
    </>
  )
}

/** Things started on demand: timers, scenes with delayed steps, Airzone routines. */
export function RoutinesPage() {
  return (
    <>
      <PageHeader
        title={t("Routines")}
        description={t(
          "Une scène regroupe plusieurs actions. Lancez-la tout de suite, plus tard une seule fois (minuterie) ou à heure fixe (programmation)."
        )}
      />
      <div className="grid gap-10">
        <TimersSection />
        <BreezoneRoutines
          title={t("Scènes")}
          description={t(
            "Plusieurs actions lancées d'un geste ; chacune peut attendre (ex. éteindre le salon tout de suite, l'étage après 2 h)."
          )}
          empty={t(
            "Aucune scène. Exemple : « Je pars » — tout éteindre sauf la chambre, qui s'éteint après 1 h."
          )}
        />
        <AirzoneRoutinesSection />
      </div>
    </>
  )
}
