import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import {
  CalendarClock,
  ChevronRight,
  Droplet,
  Flame,
  Moon,
  Power,
  Snowflake,
  type LucideIcon,
} from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import {
  commonModes,
  heaterModes,
  isMode,
  roomReadings,
  sharedMode,
  type HeaterMode,
  type HeaterRoom,
} from "@/lib/heaters"
import { errorText, formatTemp, stateNumber } from "@/lib/format"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Sparkline } from "@/components/sparkline"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip"

/** The modes of the cards and of « Tous »; Confort -1 and -2 are on the page of the room. */
export const MAIN_HEATER_MODES: HeaterMode[] = [
  "schedule",
  "comfort",
  "eco",
  "frost",
  "off",
]

export const HEATER_MODE_LABEL: Record<HeaterMode, string> = {
  schedule: t("Programme"),
  comfort: t("Confort"),
  comfort_1: t("Confort -1"),
  comfort_2: t("Confort -2"),
  eco: t("Éco"),
  frost: t("Hors-gel"),
  off: t("Arrêt"),
}

export const HEATER_MODE_ICON: Record<HeaterMode, LucideIcon> = {
  schedule: CalendarClock,
  comfort: Flame,
  comfort_1: Flame,
  comfort_2: Flame,
  eco: Moon,
  frost: Snowflake,
  off: Power,
}

/** Colors of each mode: the tones of the zones (heat, fan purple for eco, cool for frost). */
export const HEATER_MODE_TONE: Record<
  HeaterMode,
  { text: string; bg: string; ring: string; color: string }
> = {
  schedule: {
    text: "text-primary",
    bg: "bg-primary/15",
    ring: "ring-primary/40",
    color: "var(--primary)",
  },
  comfort: {
    text: "text-heat",
    bg: "bg-heat/15",
    ring: "ring-heat/40",
    color: "var(--heat)",
  },
  comfort_1: {
    text: "text-heat",
    bg: "bg-heat/15",
    ring: "ring-heat/40",
    color: "var(--heat)",
  },
  comfort_2: {
    text: "text-heat",
    bg: "bg-heat/15",
    ring: "ring-heat/40",
    color: "var(--heat)",
  },
  eco: {
    text: "text-fan",
    bg: "bg-fan/15",
    ring: "ring-fan/40",
    color: "var(--fan)",
  },
  frost: {
    text: "text-cool",
    bg: "bg-cool/15",
    ring: "ring-cool/40",
    color: "var(--cool)",
  },
  off: {
    text: "text-muted-foreground",
    bg: "bg-muted",
    ring: "ring-border",
    color: "var(--muted-foreground)",
  },
}

/** Sets a mode on several heaters: those that do not take it keep theirs. */
export function useHeaterModes() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: async ({
      heaters,
      mode,
    }: {
      heaters: DeviceView[]
      mode: HeaterMode
    }) => {
      const targets = heaters.filter(
        (d) => d.can_control && heaterModes(d).includes(mode)
      )
      await Promise.all(
        targets.map((d) => api.act(d.id, "climate.heater", "set", { mode }))
      )
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
}

/** The modes as icons with their name in a tooltip, as the modes of an Airzone system. */
export function HeaterModeToggle({
  value,
  modes = MAIN_HEATER_MODES,
  allowed,
  disabled,
  onChange,
  label,
  className,
  compact,
}: {
  value: HeaterMode | null
  modes?: HeaterMode[]
  /** The modes that can be chosen; the others are shown greyed. */
  allowed: HeaterMode[]
  disabled?: boolean
  onChange: (m: HeaterMode) => void
  label: string
  className?: string
  /** Smaller buttons, to sit beside the temperature of a card. */
  compact?: boolean
}) {
  return (
    <ToggleGroup
      type="single"
      value={value ?? ""}
      onValueChange={(v) => isMode(v) && v !== value && onChange(v)}
      aria-label={label}
      className={cn("rounded-2xl border bg-card/60 p-1", className)}
    >
      {modes.map((m) => {
        const Icon = HEATER_MODE_ICON[m]
        return (
          <Tooltip key={m}>
            <TooltipTrigger asChild>
              <ToggleGroupItem
                value={m}
                aria-label={HEATER_MODE_LABEL[m]}
                disabled={disabled || !allowed.includes(m)}
                className={cn(
                  "rounded-xl",
                  compact && "size-8 min-w-8 px-0",
                  value === m && HEATER_MODE_TONE[m].text
                )}
              >
                <Icon />
              </ToggleGroupItem>
            </TooltipTrigger>
            <TooltipContent>{HEATER_MODE_LABEL[m]}</TooltipContent>
          </Tooltip>
        )
      })}
    </ToggleGroup>
  )
}

/** The state of the heaters of a room: their mode in its color, « Modes différents » otherwise. */
export function HeaterStatus({ heaters }: { heaters: DeviceView[] }) {
  if (heaters.every((d) => !d.available))
    return <span>{t("indisponible")}</span>
  const mode = sharedMode(heaters)
  if (!mode) return <span>{t("Modes différents")}</span>
  if (mode === "off") return <span>{HEATER_MODE_LABEL.off}</span>
  const Icon = HEATER_MODE_ICON[mode]
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 font-medium",
        HEATER_MODE_TONE[mode].text
      )}
    >
      <Icon className="size-3.5" />
      {HEATER_MODE_LABEL[mode]}
    </span>
  )
}

/** The page of the room of a heater (`/climatisation/radiateurs/r12`). */
export const heaterRoomPath = (key: string) =>
  `/climatisation/radiateurs/${key}`

/** A room heated by electric heaters: the card of a zone, its modes in place of the setpoint. */
export function HeaterRoomCard({
  room,
  devices,
}: {
  room: HeaterRoom
  /** Every device of the page: the sensors of the room give its humidity. */
  devices: DeviceView[]
}) {
  const setModes = useHeaterModes()
  const mode = sharedMode(room.heaters)
  const tone = mode && mode !== "off" ? HEATER_MODE_TONE[mode] : null
  const { temp, humidity } = roomReadings(room, devices)
  const canDrive = room.heaters.some((d) => d.can_control && d.available)
  // The curve of the first heater that reads the room, else of a sensor of the room.
  const heater = room.heaters.find((d) => stateNumber(d, "room_temp") !== null)
  const sensor = room.room
    ? devices.find(
        (d) =>
          d.room_id === room.room?.id && stateNumber(d, "temperature") !== null
      )
    : undefined
  const reader = heater ?? sensor
  const history = useQuery({
    queryKey: ["device-history", reader?.id, 24],
    queryFn: () => api.deviceHistory(reader?.id ?? 0, 24, 96),
    enabled: !!reader,
    refetchInterval: 5 * 60_000,
  })
  const trend = history.data?.series[heater ? "room_temp" : "temperature"] ?? []

  return (
    <div
      className={cn(
        "relative h-full overflow-hidden rounded-3xl border bg-card p-5 transition-all",
        tone && "shadow-xl ring-1",
        tone?.ring
      )}
    >
      {tone && (
        <div
          className={cn(
            "pointer-events-none absolute -top-16 -right-16 size-48 rounded-full blur-3xl",
            tone.bg
          )}
        />
      )}
      <div className="relative min-w-0">
        <Link
          to={heaterRoomPath(room.key)}
          className="inline-flex max-w-full items-center gap-1 hover:underline"
        >
          <h3 className="truncate text-base font-semibold">{room.name}</h3>
          <ChevronRight className="size-4 shrink-0 text-muted-foreground" />
        </Link>
        <div className="mt-0.5 flex items-center gap-1.5 text-xs text-muted-foreground">
          <HeaterStatus heaters={room.heaters} />
        </div>
      </div>

      {trend.length > 1 && (
        <Sparkline
          points={trend}
          format={(v) => formatTemp(v)}
          className={cn(
            "relative mt-4 h-9 w-full",
            tone ? tone.text : "text-muted-foreground/70"
          )}
          label={t("Température sur 24 h : de {min} à {max}", {
            min: formatTemp(Math.min(...trend.map((p) => p[1]))),
            max: formatTemp(Math.max(...trend.map((p) => p[1]))),
          })}
        />
      )}

      <div
        className={cn(
          "relative flex items-end justify-between gap-3",
          trend.length > 1 ? "mt-3" : "mt-5"
        )}
      >
        <div>
          <div className="tabular text-5xl leading-none font-semibold tracking-tight">
            {formatTemp(temp)}
          </div>
          {humidity !== null && (
            <div className="mt-2 inline-flex items-center gap-1 text-xs text-muted-foreground">
              <Droplet className="size-3.5" /> {Math.round(humidity)} %
            </div>
          )}
        </div>
        <HeaterModeToggle
          value={mode}
          allowed={commonModes(room.heaters)}
          disabled={!canDrive || setModes.isPending}
          onChange={(m) => setModes.mutate({ heaters: room.heaters, mode: m })}
          label={t("Mode de {name}", { name: room.name })}
          className="border-0 bg-muted/60"
          compact
        />
      </div>
    </div>
  )
}
