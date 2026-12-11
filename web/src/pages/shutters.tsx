import { useEffect, useState } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { Blinds, ChevronDown, ChevronUp, Square } from "lucide-react"
import type { DeviceView, Room } from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import type { CoverState } from "@/lib/covers"
import {
  coverGroups,
  coverKind,
  coverText,
  familyWords,
  coverView,
  isCover,
  isMoving,
  isOpen,
  isStoppable,
  startMotion,
  stopMotion,
} from "@/lib/covers"
import { t, tn } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { Board } from "@/components/overview/board"
import { useOverview } from "@/components/overview/context"
import { useHomeData } from "@/components/overview/home-data"
import { shuttersLayout } from "@/components/overview/model"
import { SelectionContext, useSelection } from "@/components/overview/selection"
import { RoomTitle } from "@/components/room-title"
import { RoomSelect } from "@/components/room-select"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Switch } from "@/components/ui/switch"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { Slider } from "@/components/ui/slider"
import { errorText } from "@/lib/format"

type Command = {
  device: DeviceView
  action: "set" | "stop"
  position?: number
}

/** Opens or closes all the openings of a sort at once: one pair of buttons when there is one
 * sort, a menu of the sorts otherwise. Those set apart are not in any. */
function GroupButtons({
  list,
  variant,
}: {
  list: DeviceView[]
  variant: "ghost" | "outline"
}) {
  const command = useCommand()
  const groups = coverGroups(list.filter((d) => d.available && d.can_control))
  if (groups.length === 0) return null
  const every = (devices: DeviceView[], position: number) =>
    command.mutate(
      devices.map((device) => ({ device, action: "set" as const, position }))
    )
  if (groups.length === 1) {
    const [{ family, devices }] = groups
    const words = familyWords(family)
    return (
      <div className="flex flex-wrap gap-1">
        <Button
          variant={variant}
          size="sm"
          disabled={command.isPending}
          onClick={() => every(devices, 100)}
        >
          <ChevronUp /> {words.open}
        </Button>
        <Button
          variant={variant}
          size="sm"
          disabled={command.isPending}
          onClick={() => every(devices, 0)}
        >
          <ChevronDown /> {words.close}
        </Button>
      </div>
    )
  }
  const menu = (position: number) => (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant={variant} size="sm" disabled={command.isPending}>
          {position ? <ChevronUp /> : <ChevronDown />}
          {position ? t("Ouvrir…") : t("Fermer…")}
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {groups.map(({ family, devices }) => (
          <DropdownMenuItem
            key={family}
            onSelect={() => every(devices, position)}
          >
            {position ? familyWords(family).open : familyWords(family).close}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
  return (
    <div className="flex flex-wrap gap-1">
      {menu(100)}
      {menu(0)}
    </div>
  )
}

function useCommand() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (cmds: Command[]) =>
      Promise.all(
        cmds.map((c) =>
          api.act(
            c.device.id,
            "cover.position",
            c.action,
            c.action === "set" ? { position: c.position } : {}
          )
        )
      ),
    // Shown moving at once: the hardware tells its move seconds later, if at all.
    onMutate: (cmds) =>
      cmds.forEach((c) =>
        c.action === "set"
          ? startMotion(c.device, c.position ?? 0)
          : stopMotion(c.device)
      ),
    onSettled: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e, cmds) => {
      cmds.forEach((c) => stopMotion(c.device))
      toast.error(errorText(e))
    },
  })
}

/** Renders again a few times a second while a shutter moves, so its estimated move shows. */
function useMoving(device: DeviceView) {
  const [, tick] = useState(0)
  const moving = isMoving(device)
  useEffect(() => {
    if (!moving) return
    const id = setInterval(() => tick((n) => n + 1), 250)
    return () => clearInterval(id)
  }, [moving])
  return coverView(device)
}

/** A window with its shutter down to what is closed: the sky shows above the slats. */
function Window({ s, className }: { s: CoverState; className?: string }) {
  const open = Math.min(100, Math.max(0, s.position ?? 0))
  const moving = s.moving === "opening" || s.moving === "closing"
  return (
    <div
      className={cn(
        "relative overflow-hidden rounded-xl border-4 border-muted bg-gradient-to-b from-sky-400/70 via-sky-300/40 to-emerald-700/50",
        className
      )}
    >
      <div
        className={cn(
          "absolute inset-x-0 top-0 bg-[repeating-linear-gradient(180deg,var(--color-slate-300)_0_5px,var(--color-slate-400)_5px_7px)] transition-[height] dark:bg-[repeating-linear-gradient(180deg,var(--color-slate-400)_0_5px,var(--color-slate-500)_5px_7px)]",
          moving ? "duration-300 ease-linear" : "duration-700"
        )}
        style={{ height: `${100 - open}%` }}
      />
    </div>
  )
}

function Controls({
  device,
  command,
  disabled,
  size = "icon",
}: {
  device: DeviceView
  command: ReturnType<typeof useCommand>
  disabled: boolean
  size?: "icon" | "default"
}) {
  const labels = size === "default"
  return (
    <div className={cn("flex gap-2", labels ? "w-full" : "justify-center")}>
      <Button
        variant="outline"
        size={size}
        className={cn(labels && "flex-1")}
        disabled={disabled}
        aria-label={t("Ouvrir")}
        onClick={(e) => {
          e.stopPropagation()
          command.mutate([{ device, action: "set", position: 100 }])
        }}
      >
        <ChevronUp /> {labels && t("Ouvrir")}
      </Button>
      {isStoppable(device) && (
        <Button
          variant="outline"
          size={size}
          className={cn(labels && "flex-1")}
          disabled={disabled}
          aria-label={t("Stop")}
          onClick={(e) => {
            e.stopPropagation()
            command.mutate([{ device, action: "stop" }])
          }}
        >
          <Square className="fill-current" /> {labels && t("Stop")}
        </Button>
      )}
      <Button
        variant="outline"
        size={size}
        className={cn(labels && "flex-1")}
        disabled={disabled}
        aria-label={t("Fermer")}
        onClick={(e) => {
          e.stopPropagation()
          command.mutate([{ device, action: "set", position: 0 }])
        }}
      >
        <ChevronDown /> {labels && t("Fermer")}
      </Button>
    </div>
  )
}

export function ShutterCard({
  device,
  selected,
  onSelect,
  canDrive,
  fill = false,
}: {
  device: DeviceView
  selected: boolean
  onSelect: () => void
  canDrive: boolean
  /** As high as its row (a block of the overview): the window in the middle, the buttons below. */
  fill?: boolean
}) {
  const command = useCommand()
  const s = useMoving(device)
  const moving = s.moving === "opening" || s.moving === "closing"
  return (
    <Card
      className={cn(
        "cursor-pointer gap-3 rounded-3xl py-4 transition-shadow",
        selected && "ring-2 ring-primary",
        fill && "h-full"
      )}
      onClick={onSelect}
    >
      <CardContent
        className={cn(
          "grid gap-3 px-4",
          fill && "flex-1 grid-rows-[auto_1fr_auto] items-center"
        )}
      >
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <b className="block truncate">{device.name}</b>
            <span
              className={cn(
                "text-xs text-muted-foreground",
                moving && "text-primary"
              )}
            >
              {device.available ? coverText(s) : t("Indisponible")}
            </span>
          </div>
          <span className="shrink-0 text-xs text-muted-foreground">
            {coverKind(device)}
          </span>
        </div>
        <Window s={s} className="mx-auto aspect-[4/3] w-28" />
        <Controls
          device={device}
          command={command}
          disabled={!canDrive || !device.available || command.isPending}
        />
      </CardContent>
    </Card>
  )
}

function Detail({
  device,
  rooms,
  canDrive,
  admin,
}: {
  device: DeviceView
  rooms: Room[]
  canDrive: boolean
  admin: boolean
}) {
  const command = useCommand()
  const s = useMoving(device)
  const [draft, setDraft] = useState<number | null>(null)
  const moving = s.moving === "opening" || s.moving === "closing"
  // The slider shows where the shutter goes, the window where it is.
  const asked = draft ?? (moving ? s.target : s.position) ?? 0
  const room = rooms.find((r) => r.id === device.room_id)
  const disabled = !canDrive || !device.available || command.isPending
  return (
    <Card className="rounded-3xl lg:sticky lg:top-4">
      <CardHeader>
        <CardTitle className="truncate">{device.name}</CardTitle>
        <CardDescription>
          {[room?.name, coverKind(device)].filter(Boolean).join(" · ")}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-5">
        <Window
          s={draft !== null ? { position: draft } : s}
          className="aspect-[4/3] w-full"
        />
        <div className="grid gap-2">
          <div className="flex items-baseline justify-between text-sm">
            <span className="text-muted-foreground">{t("Position")}</span>
            <span className="tabular font-medium">
              {draft !== null
                ? t("Ouvert à {n} %", { n: draft })
                : device.available
                  ? coverText(s)
                  : t("Indisponible")}
            </span>
          </div>
          <Slider
            min={0}
            max={100}
            step={1}
            value={[asked]}
            disabled={disabled}
            onValueChange={([v]) => setDraft(v)}
            onValueCommit={([v]) =>
              command.mutate([{ device, action: "set", position: v }], {
                onSettled: () => setDraft(null),
              })
            }
            aria-label={t("Ouverture de {name}", { name: device.name })}
          />
          <div className="flex justify-between text-xs text-muted-foreground">
            <span>{t("Fermé")}</span>
            <span>{t("Ouvert")}</span>
          </div>
        </div>
        <Controls
          device={device}
          command={command}
          disabled={disabled}
          size="default"
        />
        {admin && (
          <div className="grid gap-1.5">
            <span className="text-xs text-muted-foreground">{t("Pièce")}</span>
            <RoomSelect deviceId={device.id} roomId={device.room_id} />
          </div>
        )}
        {admin && <ApartSwitch device={device} />}
      </CardContent>
    </Card>
  )
}

/** Leaves an opening out of the buttons that open or close them all, and of the groups of the
 * automations and the timers: a gate or a garage door is, unless told otherwise. */
function ApartSwitch({ device }: { device: DeviceView }) {
  const qc = useQueryClient()
  const save = useMutation({
    mutationFn: (apart: boolean) => api.updateDevice(device.id, { apart }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <label className="flex items-start justify-between gap-3">
      <span className="grid gap-0.5">
        <span className="text-sm font-medium">{t("À part")}</span>
        <span className="text-xs text-muted-foreground">
          {t(
            "Hors des boutons « Ouvrir tous les… » et des groupes des automatismes : piloté seul, ou quand un automatisme le nomme"
          )}
        </span>
      </span>
      <Switch
        checked={device.apart}
        disabled={save.isPending}
        onCheckedChange={(v) => save.mutate(v)}
        aria-label={t("À part")}
      />
    </label>
  )
}

/** The openings of a room (`null`: without a room): those of a sort opened or closed together,
 * and each one. */
export function ShutterRoomBlock({ room }: { room: number | null }) {
  const { devices, rooms } = useOverview()
  const { selected, select } = useSelection()
  const covers = devices.filter(isCover).filter((d) => d.room_id === room)
  if (covers.length === 0) return null
  const opened = covers.filter(isOpen)
  return (
    <section className="grid gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-baseline gap-2">
          <RoomTitle room={rooms.find((r) => r.id === room) ?? null} />
          <span className="text-sm text-muted-foreground">
            {tn(covers.length, "{n} ouverture", "{n} ouvertures")} ·{" "}
            {tn(opened.length, "{n} ouverte", "{n} ouvertes")}
          </span>
        </div>
        <GroupButtons list={covers} variant="ghost" />
      </div>
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {covers.map((d) => (
          <ShutterCard
            key={d.id}
            device={d}
            selected={selected === d.id}
            onSelect={() => select(d.id)}
            canDrive={d.can_control}
          />
        ))}
      </div>
    </section>
  )
}

export function ShuttersPage() {
  const admin = currentUser()?.role === "admin"
  // Faster while one moves: its position shows as it goes.
  useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: (q) =>
      (q.state.data ?? []).some((d) => isCover(d) && isMoving(d))
        ? 1_500
        : 5_000,
  })
  const home = useHomeData()
  const [selected, setSelected] = useState<number | null>(null)
  const all = home.page.devices.filter(isCover)
  const rooms = home.page.rooms
  const open = all.filter(isOpen)
  const shown = all.find((d) => d.id === selected) ?? all[0]
  const generated = shuttersLayout(rooms, all)
  if (home.loading)
    return (
      <>
        <PageHeader title={t("Ouvertures")} />
        <Skeleton className="h-72 w-full rounded-3xl" />
      </>
    )
  if (all.length === 0)
    return (
      <>
        <PageHeader title={t("Ouvertures")} />
        <Card className="rounded-3xl">
          <CardContent className="flex flex-col items-center gap-3 py-12 text-center">
            <span className="grid size-12 place-items-center rounded-2xl bg-primary/15 text-primary">
              <Blinds className="size-6" />
            </span>
            <div className="font-heading text-lg font-semibold">
              {t("Aucune ouverture")}
            </div>
            <p className="max-w-md text-sm text-muted-foreground">
              {t(
                "Appairez votre passerelle Legrand ou VELUX dans Réglages › Modules, avec son code HomeKit."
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
  return (
    <SelectionContext.Provider
      value={{ selected: shown?.id ?? null, select: setSelected }}
    >
      <Board
        page="shutters"
        title={t("Ouvertures")}
        description={[
          t("{open} ouverte(s) sur {total}", {
            open: open.length,
            total: all.length,
          }),
        ]}
        data={home.page}
        generated={generated}
        actions={() => <GroupButtons list={all} variant="outline" />}
        aside={
          shown && (
            <Detail
              key={shown.id}
              device={shown}
              rooms={rooms}
              canDrive={shown.can_control}
              admin={admin}
            />
          )
        }
      />
    </SelectionContext.Provider>
  )
}
