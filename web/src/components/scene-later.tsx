import { useState } from "react"
import { Link } from "react-router"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { CalendarClock, Hourglass, Sun } from "lucide-react"
import { toast } from "sonner"
import type { Automation, AutomationTrigger, Routine, Timer } from "@/lib/api"
import { api } from "@/lib/api"
import { errorText } from "@/lib/format"
import { DaysPicker } from "@/components/automations"
import { daysText } from "@/components/airzone-schedules"
import { clock } from "@/components/timers"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { t } from "@/lib/i18n"

const LATER: [number, string][] = [
  [30, t("{n} min", { n: 30 })],
  [60, t("{h} h", { h: 1 })],
  [120, t("{h} h", { h: 2 })],
  [240, t("{h} h", { h: 4 })],
  [480, t("{h} h", { h: 8 })],
]

/** Minutes from now to the next "HH:MM" (today, or tomorrow once past). */
export function minutesUntil(time: string, now = new Date()) {
  const [h, m] = time.split(":").map(Number)
  const at = new Date(now)
  at.setHours(h, m, 0, 0)
  if (at <= now) at.setDate(at.getDate() + 1)
  return Math.max(1, Math.round((at.getTime() - now.getTime()) / 60_000))
}

/** "HH:MM" now, to compare with a time input. */
function clockNow() {
  const d = new Date()
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`
}

/** The automations starting a scene at a time or with the sun. */
export function sceneSchedules(scene: Routine, automations: Automation[]) {
  return automations.filter(
    (a) =>
      a.enabled &&
      a.actions.some((s) => s.kind === "scene" && s.routine_id === scene.id) &&
      a.triggers.some((x) => x.kind === "time" || x.kind === "sun")
  )
}

/** "en semaine à 07:30", "tous les jours au coucher du soleil". */
export function whenText(trigger: AutomationTrigger) {
  if (trigger.kind === "time")
    return daysText(
      trigger.days.length ? trigger.days : [1, 2, 3, 4, 5, 6, 7],
      trigger.time
    ).toLowerCase()
  if (trigger.kind === "sun") {
    const days = daysText(
      trigger.days.length ? trigger.days : [1, 2, 3, 4, 5, 6, 7],
      null
    ).toLowerCase()
    return trigger.event === "sunrise"
      ? t("{days} au lever du soleil", { days })
      : t("{days} au coucher du soleil", { days })
  }
  return ""
}

/** The pills of a scene card: its timers waiting, and the automations starting it. */
export function ScenePills({
  timers,
  schedules,
}: {
  timers: Timer[]
  schedules: Automation[]
}) {
  if (!timers.length && !schedules.length) return null
  return (
    <div className="flex flex-wrap gap-1.5">
      {timers.map((timer) => (
        <span
          key={`t${timer.id}`}
          className="inline-flex items-center gap-1 rounded-full border border-warning/50 px-2 py-0.5 text-xs text-warning"
        >
          <Hourglass className="size-3" />
          {t("à {time}", { time: clock(timer.run_at) })}
        </span>
      ))}
      {schedules.map((a) => {
        const trigger = a.triggers.find(
          (x) => x.kind === "time" || x.kind === "sun"
        )!
        return (
          <Link
            key={`a${a.id}`}
            to={`/programmations?automation=${a.id}`}
            className="inline-flex items-center gap-1 rounded-full border border-primary/50 px-2 py-0.5 text-xs text-primary hover:bg-primary/10"
          >
            {trigger.kind === "sun" ? (
              <Sun className="size-3" />
            ) : (
              <CalendarClock className="size-3" />
            )}
            {whenText(trigger)}
          </Link>
        )
      })}
    </div>
  )
}

/** "Plus tard": a timer that starts the scene after a delay, or at a time today (or tomorrow). */
export function SceneLaterDialog({
  scene,
  open,
  onOpenChange,
}: {
  scene: Routine
  open: boolean
  onOpenChange: (o: boolean) => void
}) {
  const qc = useQueryClient()
  const [delay, setDelay] = useState("120")
  const [time, setTime] = useState("")
  const minutes = time ? minutesUntil(time) : Number(delay)
  const create = useMutation({
    mutationFn: () =>
      api.createTimer({
        delay_minutes: minutes,
        target: { kind: "scene", routine_id: scene.id },
      }),
    onSuccess: (timer) => {
      qc.invalidateQueries({ queryKey: ["timers"] })
      qc.invalidateQueries({ queryKey: ["agenda"] })
      toast.success(t("Minuterie : {label}", { label: timer.label }))
      onOpenChange(false)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>
            {t("Lancer « {name} » plus tard", { name: scene.name })}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Une seule fois. La scène est lue au moment où elle part : si vous la modifiez d'ici là, c'est la nouvelle version qui s'exécute."
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-1.5">
            <Label>{t("Dans")}</Label>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={time ? "" : delay}
              onValueChange={(v) => {
                if (!v) return
                setDelay(v)
                setTime("")
              }}
              aria-label={t("Dans")}
            >
              {LATER.map(([m, label]) => (
                <ToggleGroupItem key={m} value={String(m)}>
                  {label}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </div>
          <label className="flex items-center gap-2 text-sm">
            <span className="text-muted-foreground">{t("ou à")}</span>
            <Input
              type="time"
              className="w-32"
              value={time}
              onChange={(e) => setTime(e.target.value)}
              aria-label={t("Heure")}
            />
            {time && (
              <span className="text-muted-foreground">
                {time <= clockNow() ? t("demain") : t("aujourd'hui")}
              </span>
            )}
          </label>
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("Annuler")}
          </Button>
          <Button onClick={() => create.mutate()} disabled={create.isPending}>
            <Hourglass /> {t("Programmer")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

type Fixed = "time" | "sunrise" | "sunset"

/** "À heure fixe": an automation that starts the scene at a time or with the sun, on some days. */
export function SceneFixedDialog({
  scene,
  open,
  onOpenChange,
}: {
  scene: Routine
  open: boolean
  onOpenChange: (o: boolean) => void
}) {
  const qc = useQueryClient()
  const [when, setWhen] = useState<Fixed>("time")
  const [time, setTime] = useState("07:30")
  const [days, setDays] = useState([1, 2, 3, 4, 5])
  const trigger: AutomationTrigger =
    when === "time"
      ? { kind: "time", time, days: days.length === 7 ? [] : days }
      : {
          kind: "sun",
          event: when,
          offset_minutes: 0,
          days: days.length === 7 ? [] : days,
        }
  const name = `${scene.name} · ${whenText(trigger)}`
  const create = useMutation({
    mutationFn: () =>
      api.createAutomation({
        name,
        enabled: true,
        triggers: [trigger],
        match: "all",
        conditions: [],
        actions: [{ kind: "scene", routine_id: scene.id }],
        else: [],
        mode: "single",
        over: [],
      }),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["automations"] })
      qc.invalidateQueries({ queryKey: ["agenda"] })
      toast.success(t("Automatisme « {name} » créé", { name }))
      onOpenChange(false)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <CalendarClock className="size-5" /> {t("Lancer à heure fixe")}
          </DialogTitle>
          <DialogDescription>
            {t("« {name} » partira tout seul, chaque semaine.", {
              name: scene.name,
            })}
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-1.5">
            <Label>{t("Quand")}</Label>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={when}
              onValueChange={(v) => v && setWhen(v as Fixed)}
              aria-label={t("Quand")}
            >
              <ToggleGroupItem value="time">{t("Heure fixe")}</ToggleGroupItem>
              <ToggleGroupItem value="sunrise">
                {t("Lever du soleil")}
              </ToggleGroupItem>
              <ToggleGroupItem value="sunset">
                {t("Coucher du soleil")}
              </ToggleGroupItem>
            </ToggleGroup>
          </div>
          {when === "time" && (
            <div className="grid gap-1.5">
              <Label htmlFor="scene-fixed-time">{t("Heure")}</Label>
              <Input
                id="scene-fixed-time"
                type="time"
                className="w-32"
                value={time}
                onChange={(e) => setTime(e.target.value)}
              />
            </div>
          )}
          <div className="grid gap-1.5">
            <Label>{t("Jours")}</Label>
            <DaysPicker days={days} onChange={setDays} />
          </div>
          <p className="rounded-2xl border border-dashed p-3 text-sm text-muted-foreground">
            {t(
              "Breezone crée un automatisme « {name} », rangé dans Programmations. Vous pourrez y ajouter une condition (ex. seulement s'il fait jour).",
              { name }
            )}
          </p>
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("Annuler")}
          </Button>
          <Button
            onClick={() => create.mutate()}
            disabled={create.isPending || !days.length || !time}
          >
            {t("Créer")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
