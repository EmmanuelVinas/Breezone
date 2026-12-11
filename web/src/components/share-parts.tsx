import { useState } from "react"
import { useAllRooms, useOwnRooms } from "@/lib/selected-installation"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import type { LucideIcon } from "lucide-react"
import {
  Blinds,
  Box,
  Cctv,
  Fan,
  Lightbulb,
  Loader2,
  Plus,
  PlugZap,
  Receipt,
  SolarPanel,
  Thermometer,
  X,
  Zap,
} from "lucide-react"
import { toast } from "sonner"
import type {
  BreezoneNode,
  DeviceView,
  RoomChoice,
  SharePart,
  SharePartId,
} from "@/lib/api"
import { api } from "@/lib/api"
import { deviceType } from "@/lib/device-icons"
import { errorText } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Label } from "@/components/ui/label"
import { Switch } from "@/components/ui/switch"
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

/** The parts a share gives, in the order of the menu (keep alike with `node_devices::PARTS`). */
export const PARTS: {
  id: SharePartId
  label: string
  icon: LucideIcon
  /** Device types (`deviceType`) it holds. */
  types: string[]
}[] = [
  {
    id: "climate",
    label: t("Confort thermique"),
    icon: Thermometer,
    types: ["climate"],
  },
  {
    id: "energy",
    label: t("Énergie"),
    icon: Zap,
    types: ["energy", "battery"],
  },
  { id: "solar", label: t("Solaire"), icon: SolarPanel, types: ["solar"] },
  { id: "lights", label: t("Lumières"), icon: Lightbulb, types: ["light"] },
  {
    id: "shutters",
    label: t("Ouvertures"),
    icon: Blinds,
    types: ["shutter", "window", "door"],
  },
  {
    id: "ventilation",
    label: t("Ventilation"),
    icon: Fan,
    types: ["ventilation", "room-air"],
  },
  { id: "charging", label: t("Recharge"), icon: PlugZap, types: ["charger"] },
  { id: "cameras", label: t("Caméras"), icon: Cctv, types: ["camera"] },
  { id: "other", label: t("Prises et autres appareils"), icon: Box, types: [] },
  {
    id: "accounts",
    label: t("Linky et électricité"),
    icon: Receipt,
    types: [],
  },
]

export const partOf = (id: SharePartId) =>
  PARTS.find((p) => p.id === id) ?? PARTS.find((p) => p.id === "other")!

/** The part a device belongs to. */
export function devicePart(
  d: Pick<DeviceView, "kind" | "traits">
): SharePartId {
  const type = deviceType(d).id
  return PARTS.find((p) => p.types.includes(type))?.id ?? "other"
}

type Level = "none" | SharePart["permission"]

function LevelSelect({
  value,
  onChange,
  label,
  readOnly = false,
}: {
  value: Level
  onChange: (v: Level) => void
  label: string
  /** Read only or nothing (what the accounts read is set where it belongs). */
  readOnly?: boolean
}) {
  return (
    <Select value={value} onValueChange={(v) => onChange(v as Level)}>
      <SelectTrigger className="w-36" aria-label={label}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value="none">{t("Aucun accès")}</SelectItem>
        <SelectItem value="read">{t("Lecture seule")}</SelectItem>
        {!readOnly && <SelectItem value="control">{t("Pilotage")}</SelectItem>}
      </SelectContent>
    </Select>
  )
}

function PartIcon({ part, on }: { part: SharePartId; on: boolean }) {
  const Icon = partOf(part).icon
  return (
    <span
      className={cn(
        "grid size-8 shrink-0 place-items-center rounded-lg",
        on ? "bg-primary/15 text-primary" : "bg-muted text-muted-foreground"
      )}
    >
      <Icon className="size-4" aria-hidden />
    </span>
  )
}

/**
 * The parts this server can share, each with a level: those it has (its Airzone installations,
 * the devices of its modules), and those a share already gives.
 */
export function SharePartsEditor({
  value,
  onChange,
}: {
  value: SharePart[]
  onChange: (v: SharePart[]) => void
}) {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const installations = useQuery({
    queryKey: ["installations"],
    queryFn: api.installations,
  })
  const local = (installations.data ?? []).filter((i) => i.node_id === null)
  const linky = useQuery({
    queryKey: ["linky", 1, null],
    queryFn: () => api.linky(1),
    staleTime: 5 * 60_000,
    retry: false,
  })
  const mine = (devices.data ?? []).filter(
    (d) => d.installation_id === null && d.source !== "breezone.node"
  )
  const level = (id: SharePartId): Level =>
    value.find((p) => p.part === id)?.permission ?? "none"
  const set = (id: SharePartId, l: Level) =>
    onChange([
      ...value.filter((p) => p.part !== id),
      ...(l === "none" ? [] : [{ part: id, permission: l }]),
    ])
  const rooms = (list: DeviceView[]) =>
    new Set(list.map((d) => d.room_id).filter((r) => r !== null)).size
  const parts = PARTS.map((p) => {
    const of = mine.filter((d) => devicePart(d) === p.id)
    let sub = ""
    if (p.id === "accounts") {
      // The readings of the meter, and the price of the electricity of the homes shared.
      sub = [
        linky.data?.prm && t("Relevés Linky"),
        local.length > 0 && t("Prix de l'électricité des maisons partagées"),
      ]
        .filter(Boolean)
        .join(" · ")
    } else if (p.id === "climate" && local.length > 0) {
      sub = local.map((i) => i.name).join(", ")
      if (of.length)
        sub += " · " + tn(of.length, "{n} appareil", "{n} appareils")
    } else if (of.length) {
      sub =
        tn(of.length, "{n} appareil", "{n} appareils") +
        (rooms(of) ? " · " + tn(rooms(of), "{n} pièce", "{n} pièces") : "")
    }
    return { ...p, sub, has: sub !== "" || level(p.id) !== "none" }
  }).filter((p) => p.has)

  if (parts.length === 0)
    return (
      <p className="text-sm text-muted-foreground">
        {t("Rien à partager sur ce serveur pour l'instant.")}
      </p>
    )
  return (
    <div className="grid grid-cols-1 gap-2">
      {parts.map((p) => (
        <div
          key={p.id}
          className={cn(
            "flex items-center gap-3 rounded-xl border p-2.5 text-sm",
            level(p.id) !== "none" && "border-primary/30"
          )}
        >
          <PartIcon part={p.id} on={level(p.id) !== "none"} />
          <span className="min-w-0 flex-1">
            {p.label}
            {p.sub && (
              <span className="block truncate text-xs text-muted-foreground">
                {p.sub}
              </span>
            )}
          </span>
          <LevelSelect
            value={level(p.id)}
            onChange={(l) => set(p.id, l)}
            label={p.label}
            readOnly={p.id === "accounts"}
          />
        </div>
      ))}
    </div>
  )
}

/** Every room, or only some: chosen one by one. */
export function ShareRoomsPicker({
  value,
  onChange,
}: {
  value: number[] | null
  onChange: (v: number[] | null) => void
}) {
  // What this server shares: its own rooms, not those another server shares with it.
  const all = useOwnRooms() ?? []
  const some = value !== null
  return (
    <div className="grid gap-2">
      <div className="inline-flex w-fit rounded-xl border p-0.5 text-xs">
        {[
          {
            on: !some,
            label: t("Toutes les pièces"),
            set: () => onChange(null),
          },
          {
            on: some,
            label: t("Seulement certaines"),
            set: () => onChange(value ?? []),
          },
        ].map((x) => (
          <button
            key={x.label}
            type="button"
            aria-pressed={x.on}
            onClick={x.set}
            className={cn(
              "rounded-lg px-3 py-1.5",
              x.on ? "bg-accent font-medium" : "text-muted-foreground"
            )}
          >
            {x.label}
          </button>
        ))}
      </div>
      {some && (
        <div className="flex flex-wrap gap-1.5">
          {all.map((r) => {
            const on = value.includes(r.id)
            return (
              <button
                key={r.id}
                type="button"
                aria-pressed={on}
                onClick={() =>
                  onChange(
                    on ? value.filter((x) => x !== r.id) : [...value, r.id]
                  )
                }
                className={cn(
                  "inline-flex items-center gap-1 rounded-full border px-2.5 py-1 text-xs",
                  on
                    ? "border-transparent bg-accent"
                    : "border-dashed text-muted-foreground"
                )}
              >
                {on ? <X className="size-3" /> : <Plus className="size-3" />}
                {r.name}
              </button>
            )
          })}
        </div>
      )}
      <p className="text-xs text-muted-foreground">
        {some
          ? t(
              "Les parties choisies, limitées à ces pièces. Une pièce ajoutée plus tard n'est pas partagée tant que vous ne l'ajoutez pas ici."
            )
          : t(
              "Une partie partagée suit ce serveur : un appareil ajouté ici apparaît aussi là-bas."
            )}
      </p>
    </div>
  )
}

/** « Confort thermique, Lumières en pilotage · Énergie en lecture seule » */
export function sharePartsSummary(parts: SharePart[]) {
  const names = (p: SharePart["permission"]) =>
    parts
      .filter((x) => x.permission === p)
      .map((x) => partOf(x.part).label)
      .join(", ")
  const out = [
    names("control") && t("{parts} en pilotage", { parts: names("control") }),
    names("read") && t("{parts} en lecture seule", { parts: names("read") }),
  ].filter(Boolean)
  return out.length ? out.join(" · ") : t("rien")
}

/** « 3 pièces : Bureau, Salle de réunion, Entrée », or « Toutes les pièces ». */
export function useRoomsSummary(rooms: number[] | null) {
  const all = useAllRooms()
  if (rooms === null) return t("Toutes les pièces")
  const names = (all.data ?? [])
    .filter((r) => rooms.includes(r.id))
    .map((r) => r.name)
  return (
    tn(rooms.length, "{n} pièce", "{n} pièces") +
    (names.length ? " : " + names.join(", ") : "")
  )
}

// ---------------------------------------------------------------------------------------
// The server that receives
// ---------------------------------------------------------------------------------------

const choiceKey = (c: RoomChoice) =>
  typeof c === "string" ? c : `room:${c.room}`
const choiceOf = (k: string): RoomChoice =>
  k.startsWith("room:") ? { room: Number(k.slice(5)) } : (k as RoomChoice)

/** What this server shows of what another one shares, and where its rooms go. */
export function ReceivedDialog({
  node,
  onClose,
}: {
  node: BreezoneNode
  onClose: () => void
}) {
  const qc = useQueryClient()
  const rooms = useAllRooms()
  const shared = node.shared!
  const [hidden, setHidden] = useState<SharePartId[]>(
    shared.parts.filter((p) => !p.shown).map((p) => p.part)
  )
  const [choices, setChoices] = useState<Record<number, RoomChoice>>(() =>
    Object.fromEntries(shared.rooms.map((r) => [r.id, r.choice]))
  )
  const save = useMutation({
    mutationFn: () =>
      api.setNodeReceived(node.id, { hidden_parts: hidden, rooms: choices }),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["nodes"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["rooms"] })
      qc.invalidateQueries({ queryKey: ["status"] })
      toast.success(t("Affichage mis à jour"))
      onClose()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // The rooms of this server, without those made for what other servers share.
  const local = (rooms.data ?? []).filter(
    (r) => !shared.rooms.some((x) => r.name === `${node.name} · ${x.name}`)
  )

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {t("Ce qui s'affiche ici · {name}", { name: node.name })}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Les parties que « {name} » partage avec ce serveur. Elles apparaissent dans le menu, les routines, les automatismes et l'application, comme celles de ce serveur.",
              { name: node.name }
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label>{t("Parties reçues")}</Label>
            {shared.parts.map((p) => {
              const on = !hidden.includes(p.part)
              return (
                <label
                  key={p.part}
                  className="flex items-center gap-3 rounded-xl border p-2.5 text-sm"
                >
                  <PartIcon part={p.part} on={on} />
                  <span className="min-w-0 flex-1">
                    {partOf(p.part).label}
                    <span className="block text-xs text-muted-foreground">
                      {(p.part === "accounts"
                        ? t("Relevés et prix, sans appareil")
                        : p.part === "climate"
                          ? tn(p.count, "{n} installation", "{n} installations")
                          : tn(p.count, "{n} appareil", "{n} appareils")) +
                        " · " +
                        (p.permission === "control"
                          ? t("pilotage")
                          : t("lecture seule"))}
                    </span>
                  </span>
                  <Switch
                    checked={on}
                    onCheckedChange={(v) =>
                      setHidden((h) =>
                        v ? h.filter((x) => x !== p.part) : [...h, p.part]
                      )
                    }
                  />
                </label>
              )
            })}
          </div>
          {shared.rooms.length > 0 && (
            <div className="grid gap-2">
              <Label>{t("Pièces reçues")}</Label>
              {shared.rooms.map((r) => (
                <div key={r.id} className="flex items-center gap-3 text-sm">
                  <span className="min-w-0 flex-1">
                    {r.name}
                    <span className="block text-xs text-muted-foreground">
                      {tn(r.devices, "{n} appareil", "{n} appareils")}
                    </span>
                  </span>
                  <Select
                    value={choiceKey(choices[r.id] ?? "new")}
                    onValueChange={(k) =>
                      setChoices((c) => ({ ...c, [r.id]: choiceOf(k) }))
                    }
                  >
                    <SelectTrigger className="w-64" aria-label={r.name}>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="new">
                        {t("{node} · {room} (nouvelle)", {
                          node: node.name,
                          room: r.name,
                        })}
                      </SelectItem>
                      {local.map((l) => (
                        <SelectItem key={l.id} value={`room:${l.id}`}>
                          {l.name}
                        </SelectItem>
                      ))}
                      <SelectItem value="hidden">
                        {t("Ne pas afficher")}
                      </SelectItem>
                    </SelectContent>
                  </Select>
                </div>
              ))}
            </div>
          )}
          <p className="text-xs text-muted-foreground">
            {t(
              "Ce que « {name} » ne partage pas n'apparaît pas ici ; ce serveur ne le partage pas non plus à d'autres.",
              { name: node.name }
            )}
          </p>
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={onClose}>
            {t("Annuler")}
          </Button>
          <Button onClick={() => save.mutate()} disabled={save.isPending}>
            {save.isPending && <Loader2 className="animate-spin" />}
            {t("Enregistrer")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

/** « Confort thermique, Lumières, Volets · 3 pièces » for a server that shares parts. */
export function receivedSummary(node: BreezoneNode) {
  const shared = node.shared
  if (!shared) return null
  const parts = shared.parts.map((p) => partOf(p.part).label).join(", ")
  return shared.rooms.length
    ? `${parts} · ${tn(shared.rooms.length, "{n} pièce", "{n} pièces")}`
    : parts
}
