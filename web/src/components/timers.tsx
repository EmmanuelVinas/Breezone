import { useEffect, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Cloud, Hourglass, Plus, Thermometer, X } from "lucide-react"
import { toast } from "sonner"
import type {
  AutomationStep,
  DeviceView,
  Installation,
  Mode,
  Routine,
  Timer,
  TimerTarget,
  ZoneCommand,
} from "@/lib/api"
import { api, isDeviceAction } from "@/lib/api"
import {
  useChosenInstallations,
  useChosenRooms,
  useGoesWithChosen,
} from "@/lib/selected-installation"
import { errorText, MODE_LABEL } from "@/lib/format"
import {
  deviceType,
  DeviceTypeIcon,
  SCENE_TYPE,
  TYPES,
} from "@/lib/device-icons"
import {
  deviceStep,
  groupOptions,
  groupStep,
  homeOf,
  Pick,
  StepActionEditor,
} from "@/components/automations"
import type { Option } from "@/components/automations"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { locale, t } from "@/lib/i18n"

export const TIMER_DELAYS: [number, string][] = [
  [15, t("{n} min", { n: 15 })],
  [30, t("{n} min", { n: 30 })],
  [60, t("{h} h", { h: 1 })],
  [90, t("{h} h {m}", { h: 1, m: 30 })],
  [120, t("{h} h", { h: 2 })],
  [180, t("{h} h", { h: 3 })],
  [240, t("{h} h", { h: 4 })],
  [480, t("{h} h", { h: 8 })],
  [720, t("{h} h", { h: 12 })],
]

const CLIMATE = TYPES.find((x) => x.id === "climate")!

/** The zones' targets: everything, then per installation the installation, its groups and its zones. */
function climateTargets(installations: Installation[]) {
  const list: { key: string; label: string; target: TimerTarget }[] = []
  const many = installations.length > 1
  const named = (i: Installation, label: string) =>
    many ? `${i.name} · ${label}` : label
  if (many)
    list.push({
      key: "all",
      label: t("Toutes les installations"),
      target: { kind: "all" },
    })
  for (const i of installations.filter((i) => i.controllable)) {
    // Only the zones given with control (an installation can be given zone by zone).
    const zones = i.zones.filter((z) => z.controllable)
    if (zones.length === i.zones.length)
      list.push({
        key: `i-${i.id}`,
        label: t("{name} (toute l'installation)", { name: i.name }),
        target: { kind: "installation", installation_id: i.id },
      })
    const groups = Array.from(
      new Set(zones.map((z) => z.group).filter((g): g is string => !!g))
    ).filter((g) => i.zones.every((z) => z.group !== g || z.controllable))
    for (const g of groups)
      list.push({
        key: `g-${i.id}-${g}`,
        label: named(i, t("Groupe {name}", { name: g })),
        target: { kind: "group", installation_id: i.id, group: g },
      })
    for (const z of zones)
      list.push({
        key: `z-${i.id}-${z.system_id}-${z.zone_id}`,
        label: named(i, z.name),
        target: {
          kind: "zone",
          installation_id: i.id,
          system_id: z.system_id,
          zone_id: z.zone_id,
        },
      })
  }
  return list
}

/** The scenes a user may start later: those whose every action they may drive. */
export function startableScenes(
  scenes: Routine[],
  devices: DeviceView[],
  installations: Installation[]
) {
  const controllable = new Set(
    installations.filter((i) => i.controllable).map((i) => i.id)
  )
  return scenes.filter(
    (r) =>
      r.enabled &&
      r.actions.length > 0 &&
      r.actions.every((a) =>
        isDeviceAction(a)
          ? devices.find((d) => d.id === a.device_id)?.can_control
          : controllable.has(a.installation_id)
      )
  )
}

/** The icon of what a timer drives. */
function TimerIcon({
  timer,
  devices,
}: {
  timer: Timer
  devices: DeviceView[]
}) {
  const target = timer.target
  if (target.kind === "scene")
    return (
      <DeviceTypeIcon of={SCENE_TYPE} className="size-4 shrink-0 text-fan" />
    )
  if (target.kind === "devices") {
    const type = TYPES.find((x) => x.id === target.device_type)
    return (
      <DeviceTypeIcon
        of={type ?? SCENE_TYPE}
        className="size-4 shrink-0 text-primary"
      />
    )
  }
  if (target.kind === "device") {
    const d = devices.find((x) => x.id === target.device_id)
    return (
      <DeviceTypeIcon
        of={d ? deviceType(d) : SCENE_TYPE}
        className="size-4 shrink-0 text-primary"
      />
    )
  }
  return <Thermometer className="size-4 shrink-0 text-heat" />
}

/** "dans 1 h 58", refreshed every 30 s. */
function useCountdown(ts: number) {
  const [now, setNow] = useState(() => Date.now() / 1000)
  useEffect(() => {
    const tick = setInterval(() => setNow(Date.now() / 1000), 30_000)
    return () => clearInterval(tick)
  }, [])
  const left = Math.max(0, Math.round((ts - now) / 60))
  if (left < 1) return t("dans un instant")
  const h = Math.floor(left / 60)
  const m = left % 60
  return h
    ? t("dans {h} h {m}", { h, m: String(m).padStart(2, "0") })
    : t("dans {m} min", { m })
}

function TimerRow({ timer, devices }: { timer: Timer; devices: DeviceView[] }) {
  const qc = useQueryClient()
  const countdown = useCountdown(timer.run_at)
  const cancel = useMutation({
    mutationFn: () => api.cancelTimer(timer.id),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["timers"] })
      qc.invalidateQueries({ queryKey: ["agenda"] })
      toast.success(t("Minuterie annulée"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <div className="flex items-center gap-3 rounded-2xl border p-3">
      <TimerIcon timer={timer} devices={devices} />
      <div className="min-w-0 flex-1">
        <div className="truncate font-medium">{timer.label}</div>
        <div className="text-xs text-muted-foreground">
          {countdown} · {t("à {time}", { time: clock(timer.run_at) })}
          {timer.created_by ? ` · ${timer.created_by}` : ""}
        </div>
      </div>
      <Button
        size="sm"
        variant="ghost"
        onClick={() => cancel.mutate()}
        disabled={cancel.isPending}
      >
        <X /> {t("Annuler")}
      </Button>
    </div>
  )
}

/** "16:30". */
export function clock(ts: number) {
  return new Date(ts * 1000).toLocaleTimeString(locale(), {
    hour: "2-digit",
    minute: "2-digit",
  })
}

type ZoneAction = "off" | "on" | "setpoint" | "mode"

/** "Dans 2 h, éteindre l'étage": a scene or one action later, on the zones or any device. */
export function TimersSection() {
  const qc = useQueryClient()
  const timers = useQuery({
    queryKey: ["timers"],
    queryFn: api.timers,
    refetchInterval: 30_000,
  })
  const devicesQ = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const traits = useQuery({
    queryKey: ["traits"],
    queryFn: api.traits,
    staleTime: Infinity,
  })
  const routines = useQuery({ queryKey: ["routines"], queryFn: api.routines })
  const rooms = useChosenRooms()
  const goes = useGoesWithChosen()
  const { installations, ids } = useChosenInstallations()
  const allDevices = devicesQ.data ?? []
  // The devices of the modules that go with the installation chosen, with an action this user may run.
  const home = {
    ...homeOf({
      devices: allDevices.filter(
        (d) => d.installation_id === null && d.can_control && goes(d)
      ),
      traits: traits.data ?? [],
    }),
    rooms: rooms ?? [],
  }
  const drivable = home.devices.filter((d) => deviceStep(home, d))
  // "Tous les volets", "Volets · Salon": every device of a type, in a room or anywhere.
  const groups = groupOptions(home, drivable)
  const scenes = startableScenes(routines.data ?? [], allDevices, installations)
  const climate = climateTargets(installations)

  const options: Option[] = [
    ...scenes.map((r): Option => [`scene:${r.id}`, r.name, SCENE_TYPE]),
    ...climate.map((c): Option => [c.key, c.label, CLIMATE]),
    ...TYPES.flatMap((type) => [
      ...groups
        .filter((g) => g.type === type.id)
        .map((g): Option => [g.key, g.label, type]),
      ...drivable
        .filter((d) => deviceType(d) === type)
        .sort((a, b) => a.name.localeCompare(b.name))
        .map((d): Option => [`device:${d.id}`, d.name, type]),
    ]),
  ]

  const [delay, setDelay] = useState("120")
  const [targetKey, setTargetKey] = useState("")
  const [step, setStep] = useState<AutomationStep | null>(null)
  const [action, setAction] = useState<ZoneAction>("off")
  const [setpoint, setSetpoint] = useState("19")
  const [mode, setMode] = useState<Mode>("heating")
  const key = options.some(([k]) => k === targetKey)
    ? targetKey
    : (options.find(([k]) => !k.startsWith("scene:"))?.[0] ??
      options[0]?.[0] ??
      "")
  const [kind, id, room] = key.split(":")
  const zones = climate.find((c) => c.key === key)
  const device =
    kind === "device"
      ? home.devices.find((d) => d.id === Number(id))
      : undefined
  const roomId = room ? Number(room) : null
  // The action on the device or the group chosen: the one set, or its first.
  const deviceAction = device
    ? step?.kind === "device" && step.device_id === device.id
      ? step
      : deviceStep(home, device)
    : kind === "group"
      ? step?.kind === "group" &&
        step.device_type === id &&
        (step.room_id ?? null) === roomId
        ? step
        : groupStep(home, id, roomId)
      : null

  const create = useMutation({
    mutationFn: () => {
      const delay_minutes = Number(delay)
      if (kind === "scene")
        return api.createTimer({
          delay_minutes,
          target: { kind: "scene", routine_id: Number(id) },
        })
      if (deviceAction?.kind === "group")
        return api.createTimer({
          delay_minutes,
          target: {
            kind: "devices",
            device_type: deviceAction.device_type,
            room_id: deviceAction.room_id ?? null,
            trait: deviceAction.trait,
            action: deviceAction.action,
            params: deviceAction.params,
          },
        })
      if (deviceAction?.kind === "device")
        return api.createTimer({
          delay_minutes,
          target: {
            kind: "device",
            device_id: deviceAction.device_id,
            trait: deviceAction.trait,
            action: deviceAction.action,
            params: deviceAction.params,
          },
        })
      const command: ZoneCommand =
        action === "off"
          ? { on: false }
          : action === "on"
            ? { on: true }
            : action === "setpoint"
              ? { setpoint: Number(setpoint) }
              : { mode }
      return api.createTimer({ delay_minutes, target: zones!.target, command })
    },
    onSuccess: (timer) => {
      qc.invalidateQueries({ queryKey: ["timers"] })
      qc.invalidateQueries({ queryKey: ["agenda"] })
      toast.success(t("Minuterie : {label}", { label: timer.label }))
    },
    onError: (e) => toast.error(errorText(e)),
  })

  const shown = (timers.data ?? []).filter(
    (timer) =>
      timer.target.kind === "all" ||
      timer.target.kind === "device" ||
      timer.target.kind === "scene" ||
      timer.target.kind === "devices" ||
      ids.has(timer.target.installation_id)
  )

  return (
    <section className="grid gap-4">
      <div>
        <h2 className="flex items-center gap-2 text-lg font-semibold">
          <Hourglass className="size-5" /> {t("Minuteries")}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t(
            "Une scène ou une action, une seule fois, plus tard : sur n'importe quel appareil, pas seulement la climatisation."
          )}
        </p>
      </div>
      <Card className="rounded-3xl">
        <CardContent className="grid gap-4">
          <div className="flex flex-wrap items-end gap-3">
            <div className="grid gap-1.5">
              <Label>{t("Dans")}</Label>
              <Select value={delay} onValueChange={setDelay}>
                <SelectTrigger className="w-28">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {TIMER_DELAYS.map(([m, l]) => (
                    <SelectItem key={m} value={String(m)}>
                      {l}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="grid min-w-56 flex-1 gap-1.5 lg:flex-none">
              <Label>{t("Sur")}</Label>
              <Pick
                value={key}
                onChange={setTargetKey}
                options={options}
                placeholder={t("Choisir")}
                className="w-full lg:w-72"
              />
            </div>
            <div className="grid gap-1.5">
              <Label>{t("Action")}</Label>
              <div className="flex flex-wrap items-center gap-2">
                {kind === "scene" ? (
                  <span className="flex h-9 items-center rounded-md border px-3 text-sm">
                    {t("Lancer")}
                  </span>
                ) : deviceAction ? (
                  <StepActionEditor
                    home={home}
                    step={
                      deviceAction as Extract<
                        AutomationStep,
                        { kind: "device" | "group" }
                      >
                    }
                    onChange={setStep}
                  />
                ) : (
                  <ZoneActionFields
                    action={action}
                    setAction={setAction}
                    setpoint={setpoint}
                    setSetpoint={setSetpoint}
                    mode={mode}
                    setMode={setMode}
                  />
                )}
              </div>
            </div>
            <Button
              className="ml-auto"
              onClick={() => create.mutate()}
              disabled={!key || create.isPending}
            >
              <Plus /> {t("Programmer")}
            </Button>
          </div>
          {shown.length > 0 && (
            <div className="grid gap-2">
              <span className="text-xs text-muted-foreground">
                {t("Programmées")}
              </span>
              {shown.map((timer) => (
                <TimerRow key={timer.id} timer={timer} devices={allDevices} />
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </section>
  )
}

function ZoneActionFields({
  action,
  setAction,
  setpoint,
  setSetpoint,
  mode,
  setMode,
}: {
  action: ZoneAction
  setAction: (a: ZoneAction) => void
  setpoint: string
  setSetpoint: (v: string) => void
  mode: Mode
  setMode: (m: Mode) => void
}) {
  return (
    <>
      <Select value={action} onValueChange={(v) => setAction(v as ZoneAction)}>
        <SelectTrigger className="w-36">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="off">{t("Éteindre")}</SelectItem>
          <SelectItem value="on">{t("Allumer")}</SelectItem>
          <SelectItem value="setpoint">{t("Consigne")}</SelectItem>
          <SelectItem value="mode">{t("Mode")}</SelectItem>
        </SelectContent>
      </Select>
      {action === "setpoint" && (
        <label className="flex items-center gap-2">
          <Input
            aria-label={t("Consigne")}
            type="number"
            step="0.5"
            className="w-24"
            value={setpoint}
            onChange={(e) => setSetpoint(e.target.value)}
          />
          <span className="text-sm text-muted-foreground">°C</span>
        </label>
      )}
      {action === "mode" && (
        <Select value={mode} onValueChange={(v) => setMode(v as Mode)}>
          <SelectTrigger className="w-44" aria-label={t("Mode")}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {(["heating", "cooling", "fan", "dry", "auto"] as Mode[]).map(
              (m) => (
                <SelectItem key={m} value={m}>
                  {MODE_LABEL[m]}
                </SelectItem>
              )
            )}
          </SelectContent>
        </Select>
      )}
    </>
  )
}

/** Routines of the Airzone app (read at the hourly synchronisation; import to come). */
export function AirzoneRoutinesSection() {
  const routines = useQuery({
    queryKey: ["airzone-routines"],
    queryFn: api.airzoneRoutines,
  })
  const { chosen } = useChosenInstallations()
  const list = (routines.data ?? []).filter(
    (r) => !chosen || r.installation === chosen.name
  )
  if (!list.length) return null
  return (
    <section className="grid gap-3">
      <div>
        <h2 className="flex items-center gap-2 text-lg font-semibold">
          <Cloud className="size-5" /> {t("Routines Airzone")}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t(
            "Celles de votre compte Airzone. Leur import en scènes Breezone arrive bientôt."
          )}
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        {list.map((r, i) => (
          <Badge key={r.id ?? i} variant="outline" className="px-3 py-1">
            {r.name} · {r.installation}
          </Badge>
        ))}
      </div>
    </section>
  )
}
