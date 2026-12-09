import { useState } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { Lock, Power, Timer as TimerIcon, X } from "lucide-react"
import type { DeviceInput, DeviceView, Timer } from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import { BRAND } from "@/lib/brands"
import { errorText, kwh, watts } from "@/lib/format"
import { t } from "@/lib/i18n"
import {
  AUTO_OFF_CHOICES,
  minutesText,
  USAGES,
  type PlugUsage,
} from "@/lib/plug-usage"
import { cn } from "@/lib/utils"
import { ChartBlock } from "@/components/overview/chart-block"
import { useOverview } from "@/components/overview/context"
import { RoomSelect } from "@/components/room-select"
import { clock, TIMER_DELAYS, useCountdown } from "@/components/timers"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"

const stateOf = (d: DeviceView) => (d.state ?? {}) as Record<string, unknown>
export const plugOn = (d: DeviceView) => d.available && stateOf(d).on === true
export const plugPower = (d: DeviceView) => {
  const p = stateOf(d).power
  return typeof p === "number" ? Math.abs(p) : null
}
export const plugMeasures = (d: DeviceView) =>
  d.traits.includes("energy.power@1") || d.traits.includes("energy.meter@1")

/** The timer switching this plug, if one runs. */
function plugTimer(timers: Timer[] | undefined, id: number) {
  return (timers ?? [])
    .filter(
      (x) =>
        x.target.kind === "device" &&
        x.target.device_id === id &&
        x.target.trait === "switch.relay"
    )
    .sort((a, b) => a.run_at - b.run_at)[0]
}

function Row({
  label,
  help,
  children,
}: {
  label: string
  help?: string
  children: React.ReactNode
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 border-b py-3 last:border-b-0">
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium">{label}</div>
        {help && <div className="text-xs text-muted-foreground">{help}</div>}
      </div>
      {children}
    </div>
  )
}

function TimerCard({ d, timer }: { d: DeviceView; timer: Timer | undefined }) {
  const qc = useQueryClient()
  const done = () => {
    qc.invalidateQueries({ queryKey: ["timers"] })
    qc.invalidateQueries({ queryKey: ["devices"] })
  }
  const later = (on: boolean, minutes: number) =>
    api.createTimer({
      delay_minutes: minutes,
      target: {
        kind: "device",
        device_id: d.id,
        trait: "switch.relay",
        action: "set",
        params: { on },
      },
      label: on
        ? t("Allumer {name}", { name: d.name })
        : t("Éteindre {name}", { name: d.name }),
    })
  const forAWhile = useMutation({
    mutationFn: async (minutes: number) => {
      await api.act(d.id, "switch.relay", "set", { on: true })
      return later(false, minutes)
    },
    onSuccess: done,
    onError: (e) => toast.error(errorText(e)),
  })
  const offIn = useMutation({
    mutationFn: (minutes: number) => later(false, minutes),
    onSuccess: done,
    onError: (e) => toast.error(errorText(e)),
  })
  const cancel = useMutation({
    mutationFn: (id: number) => api.cancelTimer(id),
    onSuccess: done,
    onError: (e) => toast.error(errorText(e)),
  })
  const countdown = useCountdown(timer?.run_at ?? 0)
  const goesOn =
    timer?.target.kind === "device" && timer.target.params.on === true
  const busy = forAWhile.isPending || offIn.isPending || !d.can_control
  return (
    <section className="grid gap-3 rounded-2xl bg-muted/50 p-4">
      {timer ? (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <TimerIcon className="size-4 text-primary" />
            <span className="font-medium">
              {goesOn
                ? t("S'allume à {time}", { time: clock(timer.run_at) })
                : t("S'éteint à {time}", { time: clock(timer.run_at) })}
            </span>
            <span className="text-sm text-muted-foreground">{countdown}</span>
          </div>
          <Button
            size="sm"
            variant="ghost"
            disabled={cancel.isPending}
            onClick={() => cancel.mutate(timer.id)}
          >
            <X /> {t("Annuler")}
          </Button>
        </div>
      ) : (
        <div className="flex items-center gap-2 text-sm font-medium">
          <TimerIcon className="size-4 text-muted-foreground" />
          {t("Minuterie")}
        </div>
      )}
      <div className="flex flex-wrap gap-2">
        {[30, 60, 120].map((m) => (
          <Button
            key={m}
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() => forAWhile.mutate(m)}
          >
            {t("Allumer {time}", { time: minutesText(m) })}
          </Button>
        ))}
        <Select
          value=""
          disabled={busy}
          onValueChange={(v) => offIn.mutate(Number(v))}
        >
          <SelectTrigger size="sm" className="w-auto">
            <SelectValue placeholder={t("Éteindre dans…")} />
          </SelectTrigger>
          <SelectContent>
            {TIMER_DELAYS.map(([m, label]) => (
              <SelectItem key={m} value={String(m)}>
                {label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
    </section>
  )
}

function Settings({ d }: { d: DeviceView }) {
  const qc = useQueryClient()
  const save = useMutation({
    mutationFn: (input: DeviceInput) => api.updateDevice(d.id, input),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <section className="grid">
      <h3 className="font-heading font-semibold">
        {t("Réglages de la prise")}
      </h3>
      <p className="text-sm text-muted-foreground">
        {t("Ce qui est branché et comment la prise se comporte")}
      </p>
      <div className="grid gap-2 border-b py-3">
        <div className="text-sm font-medium">{t("Ce qui est branché")}</div>
        <ToggleGroup
          type="single"
          variant="outline"
          size="sm"
          className="flex-wrap justify-start"
          value={d.usage ?? ""}
          onValueChange={(v) =>
            save.mutate({ usage: (v || null) as PlugUsage | null })
          }
          aria-label={t("Ce qui est branché")}
        >
          {USAGES.map((u) => (
            <ToggleGroupItem key={u.id} value={u.id} className="gap-1.5">
              <u.icon /> {u.label}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <div className="text-xs text-muted-foreground">
          {t(
            "L'icône suit ce choix. Une prise « Lampe » apparaît aussi dans Lumières."
          )}
        </div>
      </div>
      {plugMeasures(d) && (
        <Row
          label={t("Libellé dans Énergie")}
          help={t(
            "Nom de sa consommation dans « En ce moment » et « Où va l'énergie » ; vide : le nom de la prise"
          )}
        >
          <Input
            key={d.measures.label ?? ""}
            className="w-48"
            defaultValue={d.measures.label ?? ""}
            placeholder={d.name}
            maxLength={60}
            onBlur={(e) => {
              const label = e.target.value.trim()
              if (label !== (d.measures.label ?? ""))
                save.mutate({ energy_label: label || null })
            }}
          />
        </Row>
      )}
      <Row
        label={t("Pièce")}
        help={t("Rangement sur cette page et dans la vue d'ensemble")}
      >
        <RoomSelect deviceId={d.id} roomId={d.room_id} className="w-48" />
      </Row>
      <Row
        label={t("Arrêt de sécurité")}
        help={t("Éteinte après ce temps allumée sans interruption")}
      >
        <Select
          value={d.auto_off ? String(d.auto_off) : "none"}
          onValueChange={(v) =>
            save.mutate({ auto_off: v === "none" ? null : Number(v) })
          }
        >
          <SelectTrigger className="w-32" aria-label={t("Arrêt de sécurité")}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="none">{t("Jamais")}</SelectItem>
            {[
              ...new Set(
                [...AUTO_OFF_CHOICES, d.auto_off ?? 30].sort((a, b) => a - b)
              ),
            ].map((m) => (
              <SelectItem key={m} value={String(m)}>
                {minutesText(m)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Row>
      <Row
        label={t("Ne pas éteindre")}
        help={t(
          "Ignorée par « Tout éteindre », les scènes et les automatismes ; l'éteindre à la main demande une confirmation"
        )}
      >
        <Switch
          checked={d.keep_on}
          onCheckedChange={(v) => save.mutate({ keep_on: v })}
          aria-label={t("Ne pas éteindre")}
        />
      </Row>
      <Row
        label={t("Favori sur l'accueil")}
        help={t("Un bouton marche / arrêt sur la vue d'ensemble et dans l'app")}
      >
        <Switch
          checked={d.favorite}
          onCheckedChange={(v) => save.mutate({ favorite: v })}
          aria-label={t("Favori sur l'accueil")}
        />
      </Row>
    </section>
  )
}

/** One plug: what it draws, its timer, its curve, and its settings. */
export function PlugSheet({
  d,
  today,
  open,
  onOpenChange,
  onSwitch,
}: {
  d: DeviceView
  today: number | null
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Switches it, asking first when it is kept on. */
  onSwitch: (on: boolean) => void
}) {
  const { rooms } = useOverview()
  const admin = currentUser()?.role === "admin"
  const timers = useQuery({
    queryKey: ["timers"],
    queryFn: api.timers,
    enabled: open,
    refetchInterval: 30_000,
  })
  const [hours, setHours] = useState(24)
  const on = plugOn(d)
  const power = plugPower(d)
  const room = rooms.find((r) => r.id === d.room_id)?.name
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="w-full gap-0 overflow-y-auto sm:max-w-lg">
        <SheetHeader>
          <SheetTitle className="flex items-center gap-2">
            {d.name}
            {d.keep_on && (
              <Lock
                className="size-4 text-muted-foreground"
                aria-label={t("Ne pas éteindre")}
              />
            )}
          </SheetTitle>
          <SheetDescription>
            {[room, BRAND[d.source] ?? d.source].filter(Boolean).join(" · ")}
          </SheetDescription>
        </SheetHeader>
        <div className="grid gap-5 px-4 pb-6">
          <div className="flex items-center gap-4">
            <Button
              size="icon"
              className={cn(
                "size-16 rounded-full",
                !on && "bg-muted text-muted-foreground hover:bg-muted/80"
              )}
              disabled={!d.available || !d.can_control}
              onClick={() => onSwitch(!on)}
              aria-pressed={on}
              aria-label={on ? t("Éteindre") : t("Allumer")}
            >
              <Power className="size-7" />
            </Button>
            <div className="grid flex-1 grid-cols-2 gap-3">
              <div className="rounded-2xl bg-muted/50 px-4 py-3">
                <div className="text-xs text-muted-foreground">
                  {t("Maintenant")}
                </div>
                <div className="tabular text-xl font-semibold">
                  {!d.available
                    ? t("Indisponible")
                    : on
                      ? power !== null
                        ? watts(power)
                        : t("Allumée")
                      : t("Éteinte")}
                </div>
              </div>
              <div className="rounded-2xl bg-muted/50 px-4 py-3">
                <div className="text-xs text-muted-foreground">
                  {t("Aujourd'hui")}
                </div>
                <div className="tabular text-xl font-semibold">
                  {plugMeasures(d) ? (today !== null ? kwh(today) : "–") : "–"}
                </div>
              </div>
            </div>
          </div>
          <TimerCard d={d} timer={plugTimer(timers.data, d.id)} />
          {plugMeasures(d) && (
            <section className="grid gap-2">
              <div className="flex items-center justify-between gap-2">
                <h3 className="font-heading font-semibold">{t("Puissance")}</h3>
                <ToggleGroup
                  type="single"
                  variant="outline"
                  size="sm"
                  value={String(hours)}
                  onValueChange={(v) => v && setHours(Number(v))}
                  aria-label={t("Période")}
                >
                  <ToggleGroupItem value="24">{t("24 h")}</ToggleGroupItem>
                  <ToggleGroupItem value="168">{t("7 j")}</ToggleGroupItem>
                </ToggleGroup>
              </div>
              <ChartBlock
                id={d.id}
                fields={["power"]}
                hours={hours}
                view="curves"
                tall={false}
              />
            </section>
          )}
          {admin && <Settings d={d} />}
          <section className="grid gap-2">
            <h3 className="font-heading font-semibold">
              {t("Programmations et automatismes")}
            </h3>
            <p className="text-sm text-muted-foreground">
              {t(
                "Ceux qui touchent une prise se gèrent dans Programmations et Routines"
              )}
            </p>
            <div className="flex flex-wrap gap-2">
              <Button asChild variant="outline" size="sm">
                <Link to="/programmations">{t("Programmations")}</Link>
              </Button>
              <Button asChild variant="outline" size="sm">
                <Link to="/routines">{t("Routines")}</Link>
              </Button>
            </div>
          </section>
        </div>
      </SheetContent>
    </Sheet>
  )
}
