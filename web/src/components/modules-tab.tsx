import { useEffect, useState, type ReactNode } from "react"
import { useChosenRooms } from "@/lib/selected-installation"
import { coverKind, coverText, coverView, isCover } from "@/lib/covers"
import { RoomSelect } from "@/components/room-select"
import { LibraryPanel } from "@/components/library-panel"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  AirVent,
  BatteryMedium,
  Cloud,
  Download,
  Blinds,
  Cctv,
  Cpu,
  CloudSun,
  Plug,
  ToggleRight,
  EyeOff,
  Fan,
  Flame,
  KeyRound,
  Lightbulb,
  Home,
  Link2,
  House,
  Loader2,
  Check,
  X,
  PlugZap,
  Plus,
  RefreshCw,
  Search,
  Speaker,
  Sun,
  Trash2,
  Undo2,
  Library,
  Pencil,
  Zap,
  Tv,
  Hexagon,
  Sparkles,
  Gauge,
  WashingMachine,
} from "lucide-react"
import { Link, useSearchParams } from "react-router"
import { toast } from "sonner"
import type {
  DeviceView,
  FoundProduct,
  MeasureRole,
  ModuleManifest,
  Room,
  SourceView,
} from "@/lib/api"
import { api } from "@/lib/api"
import { CHARGER_STATUS, chargerStatus } from "@/lib/charger"
import { inverterCounting, isInverter } from "@/lib/solar"
import { cameraEvent, forecastText, sensorText } from "@/lib/sensors"
import { errorText, kwh, relativeTime, watts } from "@/lib/format"
import { cn } from "@/lib/utils"
import { lang, t } from "@/lib/i18n"
import { traitOf } from "@/lib/generic-device"
import { deviceType } from "@/lib/device-icons"
import { GenericControls } from "@/components/generic-controls"
import { Confirm } from "@/components/confirm"
import { MqttBrokerCard, ZWaveSetupCard } from "@/components/mqtt-broker"
import {
  ZigbeeCoordinatorCard,
  ZigbeeSetupCard,
} from "@/components/zigbee-setup"
import { AddNetworkDevice, NetworkView } from "@/components/network-view"
import { holdsThread, ThreadCard } from "@/components/thread-card"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import {
  AddWithConfig,
  ModuleSettingsCard,
  extraFields,
  useDrivers,
} from "@/components/module-config"
import { brand } from "@/lib/brands"
import { HardwareSchedulesCard } from "@/components/hardware-schedules"
import { SettingsBlock } from "@/components/module-blocks"
import { GROUPS, GroupDetail, groupId } from "@/components/module-group"
import { RealtimeCard } from "@/components/realtime-areas"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"

const ROLE_LABEL: Record<MeasureRole | "none", string> = {
  none: t("Simple mesure, non comptée"),
  grid: t("Réseau (général)"),
  grid_backup: t("Réseau, en relève (comble les jours manquants)"),
  solar: t("Production solaire"),
  battery: t("Batterie"),
  consumption: t("Consommation de…"),
}

const STATE_LABEL: Record<SourceView["status"]["state"], string> = {
  online: t("Connecté"),
  offline: t("Injoignable"),
  error: t("Erreur"),
  disabled: t("Désactivé"),
  unknown: t("En attente"),
}

/** The manifests of the modules of this server, by id. */
function useManifests() {
  const modules = useQuery({
    queryKey: ["modules"],
    queryFn: api.modules,
    staleTime: 60_000,
  })
  return (id: string | undefined): ModuleManifest | undefined =>
    modules.data?.find((m) => m.id === id)?.manifest
}

/** A module whose source comes with its linked account (never added by hand). */
const withAccount = (m: ModuleManifest | undefined) =>
  !!m && m.roles.includes("driver") && m.roles.includes("account")

/** A module found by mDNS only: its hardware listens on a port of its own (HomeKit). */
const ownPort = (m: ModuleManifest | undefined) =>
  !!m?.discovery?.mdns?.length && !m.discovery.tcp?.length

const has = (m: ModuleManifest | undefined, call: string) =>
  !!m?.optional_calls?.includes(call)

/** A product typed by its address, as if the search had found it (a Hue bridge, a HomeKit accessory). */
/** The characters of a typed code that count: digits, or hexadecimal ones. */
const codeChars = (code: string, alphabet: "digits" | "hex") =>
  code.replace(alphabet === "hex" ? /[^0-9a-f]/gi : /\D/g, "")

function typed(driver: string, label: string, host: string): FoundProduct {
  return {
    brand: driver,
    driver,
    model: label,
    host,
    port: Number(host.split(":")[1] ?? 80),
    mac: null,
    device_id: null,
    firmware: null,
    note: null,
    supported: true,
    flags: 0,
    added: false,
  }
}

/** A light's state in a few words: "allumée · 50 %". */
function d_light(s: Record<string, unknown>) {
  if (
    typeof s.on !== "boolean" ||
    (s.reachable === undefined &&
      s.brightness === undefined &&
      s.color_temp === undefined)
  )
    return null
  if (s.reachable === false) return t("ne répond pas")
  if (!s.on) return t("éteinte")
  return typeof s.brightness === "number"
    ? t("allumée · {n} %", { n: s.brightness })
    : t("allumée")
}

/** The model, without repeating the source's name ("Shelly Pro 3EM (monophasé…)" → "monophasé…"). */
const wattsOf = (v: unknown) => (typeof v === "number" ? watts(v) : null)
const kwhOf = (v: unknown) => (typeof v === "number" ? kwh(v) : null)

/** The model, without repeating the source's name ("Shelly Pro 3EM (monophasé…)" → "monophasé…"). */
function modelDetail(source: SourceView) {
  const model = source.status.model
  if (!model || !model.startsWith(source.name)) return model
  const rest = model.slice(source.name.length).trim()
  return rest.replace(/^\((.*)\)$/, "$1") || null
}

function StateBadge({ status }: { status: SourceView["status"] }) {
  const tone =
    status.state === "online"
      ? "bg-success"
      : status.state === "offline" || status.state === "error"
        ? "bg-destructive"
        : "bg-muted-foreground"
  return (
    <Badge variant="outline" className="gap-1.5">
      <span className={`size-2 rounded-full ${tone}`} />
      {STATE_LABEL[status.state]}
    </Badge>
  )
}

/** One measure or relay of a source: its values, its name, and what it stands for. */
function DeviceRow({
  device,
  devices,
  rooms,
}: {
  device: DeviceView
  devices: DeviceView[]
  rooms: Room[]
}) {
  const qc = useQueryClient()
  const catalog = useQuery({ queryKey: ["traits"], queryFn: api.traits })
  // What it is (« Pont Zigbee », « Capteur d'ambiance »…): the trait of its kind, else its first.
  const kindTrait =
    device.traits.find((x) => x.split("@")[0] === device.kind) ??
    device.traits[0]
  const type = kindTrait && traitOf(catalog.data, kindTrait)?.label[lang()]
  // Draft while typing; otherwise the current name (which may change from elsewhere).
  const [draft, setDraft] = useState<string | null>(null)
  const name = draft ?? device.name
  const [labelDraft, setLabelDraft] = useState<string | null>(null)
  const save = useMutation({
    mutationFn: (input: Parameters<typeof api.updateDevice>[1]) =>
      api.updateDevice(device.id, input),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const ignore = useMutation({
    mutationFn: () =>
      api.setSourceTwin(device.source_id!, {
        reference: device.reference as string,
        choice: "ignore",
      }),
    onSuccess: (v) => {
      qc.setQueryData(["twins", device.source_id], v)
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // While saving: what was chosen shows at once, with a spinner on its select.
  const pending = save.isPending ? save.variables : undefined
  const busy = (key: string) => !!pending && key in pending
  const role =
    pending && "role" in pending ? (pending.role ?? null) : device.role
  const measuresDevice =
    pending && "measures_device_id" in pending
      ? (pending.measures_device_id ?? null)
      : device.measures.device_id
  const measuresRoom =
    pending && "measures_room_id" in pending
      ? (pending.measures_room_id ?? null)
      : device.measures.room_id
  const spinner = (key: string) =>
    busy(key) && <Loader2 className="animate-spin text-muted-foreground" />
  const measuresEnergy = device.traits.some((x) =>
    x.startsWith("energy.power@")
  )
  const counting = isInverter(device) ? inverterCounting(device, devices) : null
  const inverters = devices.filter((d) => d.id !== device.id && isInverter(d))
  const target = measuresDevice
    ? `d:${measuresDevice}`
    : measuresRoom
      ? `r:${measuresRoom}`
      : "none"
  const s = device.state ?? {}
  const values = [
    d_light(s),
    isCover(device)
      ? `${coverKind(device)} · ${coverText(coverView(device))}`
      : null,
    device.traits.includes("button@1") && typeof s.buttons === "number"
      ? [
          t("{n} boutons", { n: s.buttons }),
          typeof s.last_button === "number" &&
            t("dernier appui : bouton {n}", { n: s.last_button }),
        ]
          .filter(Boolean)
          .join(" · ")
      : null,
    device.kind.startsWith("ventilation.") && typeof s.flow === "number"
      ? [
          t("{n} m³/h", { n: Math.round(s.flow) }),
          typeof s.level === "number" ? `${s.level} %` : null,
          s.boost === true ? t("boost") : null,
        ]
          .filter(Boolean)
          .join(" · ")
      : null,
    typeof s.status === "string"
      ? (CHARGER_STATUS[chargerStatus(s)] ?? s.status)
      : null,
    device.traits.includes("camera@1")
      ? [
          s.online === true ? t("en ligne") : t("hors ligne"),
          typeof s.last_event === "string" &&
            typeof s.last_event_at === "number" &&
            `${cameraEvent(s.last_event)} ${relativeTime(s.last_event_at)}`,
        ]
          .filter(Boolean)
          .join(" · ")
      : null,
    device.traits.some((x) => /^(environment\.sensor@|sensor\.)/.test(x))
      ? sensorText(s)
      : null,
    wattsOf(s.power),
    device.traits.includes("solar.forecast@1") ? forecastText(s) : null,
    typeof s.on === "boolean" && !d_light(s)
      ? s.on
        ? t("allumé")
        : t("éteint")
      : null,
    kwhOf(s.energy_in) &&
      t("{value} consommés", { value: kwhOf(s.energy_in)! }),
    typeof s.energy_out === "number" && s.energy_out > 0
      ? t("{value} injectés", { value: kwhOf(s.energy_out)! })
      : null,
    typeof s.energy_today === "number" &&
    !device.traits.includes("solar.forecast@1")
      ? t("{value} aujourd'hui", { value: kwhOf(s.energy_today)! })
      : null,
    typeof s.session_energy === "number" && s.session_energy > 0
      ? t("{value} cette session", { value: kwhOf(s.session_energy)! })
      : null,
  ].filter(Boolean)

  return (
    <div className="grid gap-3 rounded-2xl border p-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center">
      <div className="min-w-0 space-y-1">
        <div className="flex items-center gap-1">
          <Input
            value={name}
            aria-label={t("Nom")}
            className="h-8 max-w-72 font-medium"
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => {
              if (draft !== null && draft.trim() !== device.name)
                save.mutate({ name: draft.trim() })
              setDraft(null)
            }}
          />
          {device.source_id !== null &&
            typeof device.reference === "string" && (
              <Confirm
                title={t("Ignorer « {name} » ?", { name: device.name })}
                description={t(
                  "Il disparaît de Breezone avec son historique et ses réglages. Vous pourrez le rétablir depuis « Appareils ignorés »."
                )}
                onConfirm={() => ignore.mutate()}
              >
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-8 text-muted-foreground"
                  title={t("Ignorer cet appareil")}
                  aria-label={t("Ignorer cet appareil")}
                  disabled={ignore.isPending}
                >
                  {ignore.isPending ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <EyeOff />
                  )}
                </Button>
              </Confirm>
            )}
        </div>
        <div className="tabular text-xs text-muted-foreground">
          {[type, device.available ? values.join(" · ") : t("Indisponible")]
            .filter(Boolean)
            .join(" · ")}
        </div>
        {/* A kind without a page of its own (a Zigbee bridge, a speaker): its controls are here. */}
        {device.available &&
          ["other", "speaker"].includes(deviceType(device).id) && (
            <div className="pt-2">
              <GenericControls d={device} />
            </div>
          )}
      </div>
      {measuresEnergy && counting && (
        <div className="flex flex-wrap items-center justify-end gap-2">
          <div className="text-right text-sm">
            <div className="font-medium text-warning">
              {t("Production solaire")}
            </div>
            <div className="text-xs text-muted-foreground">
              {counting.counted
                ? counting.by
                  ? t("comptée par « {name} »", { name: counting.by.name })
                  : counting.forced
                    ? t("toujours comptée")
                    : t("comptée d'office")
                : t("non comptée : « {name} » mesure déjà la production", {
                    name: counting.overlap.name,
                  })}
            </div>
          </div>
          {(!counting.counted || counting.forced) && (
            <Select
              value={role === "solar" ? "always" : "auto"}
              onValueChange={(v) =>
                save.mutate({ role: v === "always" ? "solar" : null })
              }
            >
              <SelectTrigger className="w-48" aria-label={t("Rôle")}>
                {spinner("role")}
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="auto">{t("Automatique")}</SelectItem>
                <SelectItem value="always">{t("Toujours compter")}</SelectItem>
              </SelectContent>
            </Select>
          )}
        </div>
      )}
      {measuresEnergy && !isInverter(device) && (
        <div className="flex flex-wrap items-center gap-2">
          <Select
            value={role ?? "none"}
            onValueChange={(v) => {
              // One grid for the whole home: the one that was fills its gaps from now on.
              const was = devices.find(
                (d) => d.id !== device.id && d.role === "grid"
              )
              save.mutate(
                { role: v === "none" ? null : (v as MeasureRole) },
                {
                  onSuccess: () => {
                    if (v === "grid" && was)
                      toast.info(
                        t("« {name} » passe en relève du réseau", {
                          name: was.name,
                        })
                      )
                  },
                }
              )
            }}
          >
            <SelectTrigger className="w-48" aria-label={t("Rôle")}>
              {spinner("role")}
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {(Object.keys(ROLE_LABEL) as (MeasureRole | "none")[]).map(
                (r) => (
                  <SelectItem key={r} value={r}>
                    {ROLE_LABEL[r]}
                  </SelectItem>
                )
              )}
            </SelectContent>
          </Select>
          {role === "solar" && inverters.length > 0 && (
            <Select
              value={measuresDevice ? `d:${measuresDevice}` : "none"}
              onValueChange={(v) =>
                save.mutate({
                  measures_device_id: v.startsWith("d:")
                    ? Number(v.slice(2))
                    : null,
                })
              }
            >
              <SelectTrigger className="w-56" aria-label={t("Production de")}>
                {spinner("measures_device_id")}
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="none">
                  {t("Une autre production")}
                </SelectItem>
                {inverters.map((d) => (
                  <SelectItem key={d.id} value={`d:${d.id}`}>
                    {t("Production de {name}", { name: d.name })}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
          {role === "consumption" && (
            <Select
              value={target}
              onValueChange={(v) =>
                save.mutate({
                  measures_device_id: v.startsWith("d:")
                    ? Number(v.slice(2))
                    : null,
                  measures_room_id: v.startsWith("r:")
                    ? Number(v.slice(2))
                    : null,
                })
              }
            >
              <SelectTrigger className="w-56" aria-label={t("Mesure")}>
                {spinner("measures_device_id")}
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="none">{t("Autres usages")}</SelectItem>
                {devices
                  .filter(
                    (d) =>
                      d.id !== device.id && d.role === null && !isInverter(d)
                  )
                  .map((d) => (
                    <SelectItem key={d.id} value={`d:${d.id}`}>
                      {d.name}
                    </SelectItem>
                  ))}
                {rooms.map((r) => (
                  <SelectItem key={`r${r.id}`} value={`r:${r.id}`}>
                    {t("Pièce : {name}", { name: r.name })}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
          {(role === "consumption" ||
            // A charger counts as a consumption without being told.
            (role === null && device.traits.includes("ev.charger@1"))) && (
            <Input
              value={labelDraft ?? device.measures.label ?? ""}
              aria-label={t("Libellé dans Énergie")}
              title={t("Libellé dans Énergie")}
              // What the energy page shows without a label.
              placeholder={
                (measuresDevice
                  ? devices.find((d) => d.id === measuresDevice)?.name
                  : measuresRoom
                    ? rooms.find((r) => r.id === measuresRoom)?.name
                    : undefined) ?? device.name
              }
              className="w-48"
              maxLength={60}
              onChange={(e) => setLabelDraft(e.target.value)}
              onBlur={() => {
                if (
                  labelDraft !== null &&
                  labelDraft.trim() !== (device.measures.label ?? "")
                )
                  save.mutate({ energy_label: labelDraft.trim() || null })
                setLabelDraft(null)
              }}
            />
          )}
        </div>
      )}
      {!measuresEnergy && (
        <RoomSelect
          deviceId={device.id}
          roomId={device.room_id}
          className="w-48"
        />
      )}
    </div>
  )
}

/** The Renson API key: it unlocks the measures of each room, and the unit keeps it. */
function RensonKey({
  sourceId,
  unlocked,
}: {
  sourceId: number
  unlocked: boolean
}) {
  const qc = useQueryClient()
  const [key, setKey] = useState("")
  const unlock = useMutation({
    mutationFn: () => api.unlockSource(sourceId, key.trim()),
    onSuccess: (r) => {
      if (r.accepted) {
        toast.success(t("Clé acceptée : les mesures des pièces arrivent"))
        setKey("")
        qc.invalidateQueries({ queryKey: ["devices"] })
      } else
        toast.error(t("La Healthbox refuse cette clé (expirée ou fausse ?)"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div className="grid gap-1.5">
          <CardTitle>{t("Mesures des pièces")}</CardTitle>
          <CardDescription>
            {unlocked
              ? t(
                  "La clé API est active : l'humidité, le CO₂, les COV et la température de chaque pièce sont lus."
                )
              : t(
                  "Sans clé, la Healthbox donne les débits et la qualité de l'air globale. Renson fournit gratuitement, sur demande à son support, une clé API qui ajoute l'humidité, le CO₂, les COV et la température de chaque pièce."
                )}
          </CardDescription>
        </div>
        {unlocked && <Badge variant="secondary">{t("Clé active")}</Badge>}
      </CardHeader>
      {!unlocked && (
        <CardContent>
          <form
            className="flex flex-wrap gap-2"
            onSubmit={(e) => {
              e.preventDefault()
              if (key.trim()) unlock.mutate()
            }}
          >
            <Input
              className="min-w-56 flex-1 font-mono"
              value={key}
              maxLength={200}
              autoComplete="off"
              spellCheck={false}
              placeholder={t("Clé API Renson")}
              aria-label={t("Clé API Renson")}
              onChange={(e) => setKey(e.target.value)}
            />
            <Button type="submit" disabled={!key.trim() || unlock.isPending}>
              {unlock.isPending ? (
                <Loader2 className="animate-spin" />
              ) : (
                <KeyRound />
              )}
              {t("Activer")}
            </Button>
          </form>
          <p className="mt-2 text-xs text-muted-foreground">
            {t(
              "La clé est donnée à la Healthbox, qui la garde : Breezone ne l'enregistre pas."
            )}
          </p>
        </CardContent>
      )}
    </Card>
  )
}

/** What each driver reads and writes, and how it is reached (Settings › Modules › detail). */
const DRIVER: Record<
  string,
  {
    icon: typeof Zap
    tone: string
    connection: string
    every: string
    reads: string
    writes: string
    note?: string
  }
> = {
  shelly: {
    icon: Zap,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API RPC locale du Shelly : aucun compte Shelly Cloud nécessaire"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "puissance, tension, intensité, énergie consommée et injectée de chaque voie ; état des relais"
    ),
    writes: t("marche et arrêt des relais ; mode des radiateurs à fil pilote"),
    note: t(
      "Des relais câblés sur le fil pilote de radiateurs avec des diodes deviennent des radiateurs (case « fil pilote » de la source) : les relais 1 et 2 pilotent un radiateur, le premier pour l'alternance négative (Hors-gel), le second pour la positive (Arrêt). Un relais seul donne Confort et Hors-gel."
    ),
  },
  trydan: {
    icon: PlugZap,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API HTTP locale de la borne : aucun compte ni réglage dans V2C Cloud"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "état, véhicule branché, puissance, énergie et durée de la session, intensité, pause, verrou"
    ),
    writes: t(
      "intensité (6 à 32 A), lancement et arrêt de la charge, verrou, mode dynamique"
    ),
    note: t(
      "L'API locale de la Trydan n'a pas de mot de passe : tout appareil du réseau local peut la piloter. Réservez-lui une adresse IP fixe (bail DHCP) ; si elle change, « Rechercher » retrouve la borne."
    ),
  },
  ambiance: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Aucun matériel nécessaire : la table joue sur cet appareil (le navigateur) ou sur les enceintes des autres modules (Sonos…)"
    ),
    every: t("toutes les 3 s"),
    reads: t(
      "ce que joue chaque platine (par la première de ses enceintes), ses enceintes, le crossfader et le volume général"
    ),
    writes: t(
      "lecture, volume et favori de chaque platine, regroupement de ses enceintes, crossfader avec ou sans fondu, noms et couleurs des pads"
    ),
    note: t(
      "Ajoutez la table : la page « Ambiance » apparaît dans le menu, même sans enceinte. Chaque platine y reçoit ses enceintes, ou joue sur cet appareil. Les pads sont des boutons que les automatisations écoutent."
    ),
  },
  sonos: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale des enceintes (port 1400), par l'une d'elles : sans compte Sonos"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "lecture en cours (titre, artiste, radio, télévision), volume, son coupé, favoris et groupes de chaque enceinte"
    ),
    writes: t(
      "lecture et pause, morceau suivant ou précédent, volume, son coupé, favori à jouer, regroupement des enceintes"
    ),
    note: t(
      "Une seule source pour tout le réseau Sonos : les enceintes arrière, le caisson et la seconde enceinte d'une paire stéréo font partie de leur enceinte principale. Les favoris se gèrent dans l'application Sonos."
    ),
  },
  hue: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale du pont Hue : ajouté avec son bouton, sans compte Philips Hue"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "état, intensité, température de blanc et couleur de chaque lumière, et si elle répond"
    ),
    writes: t("marche et arrêt, intensité, température de blanc et couleur"),
    note: t(
      "Les lampes, pièces et scènes restent gérées par l'application Hue : Breezone les lit et les pilote, sans rien y changer."
    ),
  },
  overkiz: {
    icon: Blinds,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de la box (port 8443) : jeton créé dans l'application Energeasy Connect, ou une seule fois depuis le compte Somfy pour une TaHoma ; ensuite sans cloud"
    ),
    every: t("toutes les 3 s, par les changements que la box signale"),
    reads: t(
      "position des volets, stores bannes, portails et portes de garage, marche et arrêt des lumières (et leur intensité) et des prises, appareils injoignables"
    ),
    writes: t(
      "position et arrêt des volets, stores bannes, portails et portes de garage, marche, arrêt et intensité des lumières, marche et arrêt des prises"
    ),
    note: t(
      "TaHoma, TaHoma Switch, Connexoon : activez le mode développeur de la box sur somfy.com, puis donnez l'e-mail et le mot de passe du compte Somfy ; Breezone crée le jeton local une fois. Energeasy Connect : le jeton se crée dans l'application, Réglages › Ma maison › Maintenance › la box › API locale (box V2, V3 et Rail DIN ; la première box n'en a pas). Les appareils RTS, qui ne disent pas leur position, et les scénarios restent dans l'application."
    ),
  },
  renson: {
    icon: Fan,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de la Healthbox : aucun compte Renson nécessaire"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "débit d'air de la maison et de chaque bouche, profil, boost en cours, qualité de l'air et pièce la plus en demande ; avec la clé API : humidité, CO₂, COV et température de chaque pièce"
    ),
    writes: t(
      "boost d'une pièce ou de toute la maison, profil de chaque pièce"
    ),
    note: t(
      "Les bouches, pièces et profils restent réglés dans l'application Renson : Breezone les lit et lance les boosts, sans rien changer d'autre."
    ),
  },
  homekit: {
    icon: Blinds,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "HomeKit en local : appairé avec le code de l'accessoire, sans Apple Maison ni compte"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "position et mouvement des volets et fenêtres, état des prises, interrupteurs et lumières, appuis sur les boutons des télécommandes"
    ),
    writes: t(
      "ouverture et arrêt des volets, marche et arrêt des prises et lumières"
    ),
    note: t(
      "Ce que font les boutons des télécommandes se règle dans l'application du fabricant (Legrand…) : Breezone montre les appuis, sans rien déclencher de son côté. Retirer ce module supprime l'appairage de Breezone sur l'accessoire, et rien d'autre : ce que l'application du fabricant a configuré ne change pas."
    ),
  },
  hoymiles: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Protocole local de la clé Wi-Fi (port 10081) : aucun compte S-Miles Cloud nécessaire"
    ),
    every: t("toutes les 30 s (la clé supporte mal les relevés fréquents)"),
    reads: t(
      "puissance, tension, fréquence, température et production de chaque micro-onduleur ; puissance et production de chaque panneau"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Les clés au micrologiciel récent chiffrent leurs messages : Breezone lit la clé de chiffrement qu'elles donnent et déchiffre, sans réglage."
    ),
  },
  deye: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Protocole local du boîtier Wi-Fi intégré (Solarman, port 8899) : aucun compte Solarman ou Deye Cloud nécessaire"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "puissance, tension, intensité, fréquence, température et production du micro-onduleur ; puissance et production de chaque entrée"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Le numéro de série du boîtier Wi-Fi est lu sur sa page web (identifiant admin). Si le boîtier ferme le port 8899, Breezone lit sa page web : puissance et production seulement, sans les panneaux. Le boîtier s'éteint la nuit avec les panneaux."
    ),
  },
  hoben: {
    icon: Flame,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Service MyHoben, par l'identifiant du poêle (menu Wi-Fi) : le poêle n'a pas d'accès local"
    ),
    every: t("toutes les minutes"),
    reads: t(
      "température de la pièce, consigne, état, puissance, température des fumées, défaut, mode et ventilation"
    ),
    writes: t(
      "consigne, pour la durée réglée (comme la dérogation de l'application)"
    ),
    note: t(
      "Poêles Hoben et Fondis Modbox Granulés. La marche et l'arrêt restent dans l'application MyHoben pour l'instant. Si MyHoben demande un code d'autorisation, saisissez-le dans les réglages du poêle."
    ),
  },
  netatmo: {
    icon: Cloud,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Cloud de Netatmo, par le compte lié (Réglages › Comptes et services) : en complément du local"
    ),
    every: t("toutes les minutes (le cloud limite les appels)"),
    reads: t(
      "lignes de l'Écocompteur, et ce que le local n'a pas : volets, prises, lumières absents de HomeKit"
    ),
    writes: t("position et arrêt des volets, marche et arrêt, intensité"),
    note: t(
      "Un appareil déjà présent en local (même nom et même type, par HomeKit) n'est pas ajouté une seconde fois : il reste piloté en local, et passe par le cloud seulement pour ce que le local ne sait pas faire (arrêter un volet Legrand en cours de route) ou quand le local ne répond plus."
    ),
  },
  anker_cloud: {
    icon: BatteryMedium,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Cloud d'Anker, par le compte lié (Réglages › Comptes et services) : la SolarBank n'a pas d'accès local"
    ),
    every: t("toutes les minutes"),
    reads: t(
      "charge de la batterie, puissance de charge ou de décharge, puissance des panneaux reliés et puissance envoyée à la maison"
    ),
    writes: t("rien pour l'instant"),
    note: t(
      "L'API est celle de l'application Anker, sans documentation d'Anker : elle peut changer sans prévenir. Le cloud met à jour une SolarBank 2 toutes les quelques minutes."
    ),
  },
  ezviz: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Cloud d'EZVIZ, par le compte lié (Réglages › Comptes et services), comme l'application EZVIZ"
    ),
    every: t("toutes les 8 s (pour les coups de sonnette)"),
    reads: t(
      "caméras et sonnettes : en ligne, dernier événement (mouvement, personne, appel) et son image"
    ),
    writes: t("rien pour l'instant"),
    note: t(
      "Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Les images chiffrées par EZVIZ se lisent avec le code de vérification des caméras (sur leur étiquette), donné dans le compte."
    ),
  },
  esphome: {
    icon: Cpu,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API native d'ESPHome (port 6053), chiffrée avec la clé de l'appareil : une connexion gardée ouverte, l'appareil envoie chaque changement"
    ),
    every: t("en direct"),
    reads: t(
      "interrupteurs, lumières, volets, puissances, et température, humidité, pression, CO₂ et luminosité"
    ),
    writes: t(
      "marche et arrêt, intensité, température de blanc et couleur des lumières, position et arrêt des volets"
    ),
    note: t(
      "La clé est celle de la section « api: encryption: key » de la configuration ESPHome de l'appareil. Un appareil sans chiffrement s'ajoute sans clé."
    ),
  },
  tasmota: {
    icon: ToggleRight,
    tone: "bg-warning/15 text-warning",
    connection: t("API HTTP locale de Tasmota : aucun compte nécessaire"),
    every: t("toutes les 10 s"),
    reads: t(
      "état des relais et des lumières, puissance, tension, intensité et énergie, capteurs de température, humidité, pression, CO₂ et luminosité"
    ),
    writes: t(
      "marche et arrêt des relais, intensité, température de blanc et couleur des lumières"
    ),
  },
  mqtt: {
    icon: Cpu,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Broker MQTT du réseau local, ou celui de Breezone : les appareils s'annoncent eux-mêmes (découverte MQTT standard)"
    ),
    every: t("en direct"),
    reads: t(
      "prises, lumières, volets, thermostats, ventilateurs, serrures, capteurs et télécommandes annoncés sur le broker"
    ),
    writes: t(
      "marche et arrêt, intensité et couleur, position des volets, consigne et mode, vitesse des ventilateurs, verrouillage"
    ),
    note: t(
      "Les appareils Zigbee2MQTT, ESPHome, Tasmota et Shelly sont laissés à leur propre module, sauf si la case du module MQTT est cochée."
    ),
  },
  tuya: {
    icon: Cloud,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Cloud de Tuya pour la liste et les clés (projet gratuit de platform.tuya.com lié au compte Smart Life ou Tuya), puis le réseau local pour chaque appareil qui s'y annonce"
    ),
    every: t("en direct sur le réseau local, toutes les minutes par le cloud"),
    reads: t(
      "prises et multiprises avec leur puissance, lumières, volets, thermostats, climatiseurs, ventilateurs et capteurs"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, consigne et mode, vitesse des ventilateurs"
    ),
    note: t(
      "Sur platform.tuya.com : créez un projet cloud (Smart Home, même centre de données que votre compte), notez l'Access ID et l'Access Secret, puis liez le compte de l'application (Devices › Link App Account) et copiez son UID. Les codes qu'un appareil envoie sans correspondance dans Breezone apparaissent dans le diagnostic du module."
    ),
  },
  sonoff: {
    icon: Plug,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Votre compte eWeLink pour la liste et les clés (application gratuite de dev.ewelink.cc), puis le réseau local pour chaque appareil qui s'y annonce"
    ),
    every: t("en direct sur le réseau local, toutes les minutes par le cloud"),
    reads: t(
      "relais, prises et interrupteurs (chaque voie) avec leur puissance, variateur D1, capteur d'ouverture DW2, température et humidité des TH"
    ),
    writes: t("marche et arrêt de chaque voie, intensité du variateur"),
    note: t(
      "Sur dev.ewelink.cc : connectez-vous avec votre compte eWeLink, créez une application (gratuite) et notez son App ID et son App Secret. Breezone se connecte avec l'e-mail et le mot de passe du compte pour connaître les appareils et leurs clés, puis pilote directement ceux qu'il entend sur le réseau local : le conteneur doit être sur le réseau de l'hôte."
    ),
  },
  electricity_maps: {
    icon: Gauge,
    tone: "bg-success/15 text-success",
    connection: t(
      "Service en ligne Electricity Maps, avec votre clé d'API personnelle (gratuite)"
    ),
    every: t("toutes les 15 min"),
    reads: t(
      "intensité carbone de l'électricité du réseau, part bas carbone et part renouvelable"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Sur electricitymaps.com, créez un compte gratuit et copiez votre clé d'API. Laissez la zone vide pour celle de la maison, ou donnez-la (FR, BE, DE…). Les mesures servent dans les automatismes : lancer un appareil quand le réseau est peu carboné."
    ),
  },
  fritzbox: {
    icon: Plug,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Interface locale de la FRITZ!Box, avec un utilisateur de la box qui a le droit Smart Home"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "prises FRITZ!DECT avec leur puissance et leur consommation, têtes thermostatiques, volets, ampoules, contacts de porte et de fenêtre, température et humidité"
    ),
    writes: t(
      "marche et arrêt des prises, consigne et arrêt des thermostats, position des volets, ampoules (intensité, blanc, couleur)"
    ),
    note: t(
      "Dans la FRITZ!Box (Système › Utilisateurs FRITZ!Box), donnez à un utilisateur le droit « Smart Home » et utilisez son nom et son mot de passe. Les groupes et les modèles de la box ne sont pas repris : chaque appareil apparaît seul."
    ),
  },
  smlight: {
    icon: Cpu,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de l'adaptateur (Ethernet ou Wi-Fi), sans compte ; l'utilisateur et le mot de passe de son interface web s'il en demande"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "température de chaque radio et du processeur, rôle de chaque radio (coordinateur Zigbee, routeur, Thread, Z-Wave), pile Zigbee ou Thread connectée, Ethernet ou Wi-Fi, micrologiciels"
    ),
    writes: t(
      "redémarrer l'adaptateur ou une radio, éteindre les voyants, mode nuit des voyants"
    ),
    note: t(
      "Le module ne remplace pas Zigbee2MQTT ni le serveur Matter : il surveille l'adaptateur qu'ils utilisent. Un micrologiciel antérieur à 2.0 est à mettre à jour depuis l'interface web de l'adaptateur."
    ),
  },
  ecowitt: {
    icon: CloudSun,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale de la passerelle ou de la console (HTTP), sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "température, humidité et pression extérieures et intérieures, point de rosée, ressenti, vent et rafales, direction du vent, pluie, rayonnement solaire, indice UV ; capteurs de pièce, humidité du sol, particules fines, CO₂, fuites et foudre reçus par la passerelle"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Passerelles GW1100, GW1200, GW2000, GW3000 et consoles récentes. Les valeurs sont converties en °C, hPa, km/h et mm, quelles que soient les unités choisies sur la passerelle. L'ancienne GW1000 n'a pas cette API."
    ),
  },
  nut: {
    icon: BatteryMedium,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Serveur NUT du réseau local (un NAS, un Raspberry Pi), sans compte ; un utilisateur du serveur pour les commandes"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "charge de la batterie, autonomie, charge de sortie, puissance fournie, coupure de courant (sur batterie) et batterie à remplacer"
    ),
    writes: t(
      "couper le bip, tester la batterie, prises pilotables de l'onduleur (avec un utilisateur)"
    ),
    note: t(
      "Activez le serveur réseau NUT de l'appareil où l'onduleur est branché et autorisez l'adresse de Breezone. La lecture ne demande pas d'utilisateur ; pour les commandes, donnez un utilisateur qui a le droit instcmds. La coupure de courant sert dans les automatismes : prévenir, éteindre des appareils."
    ),
  },
  homeconnect: {
    icon: WashingMachine,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API officielle de Home Connect, avec l'application du compte (Réglages › Comptes et services) ; les changements arrivent en direct par son flux d'événements"
    ),
    every: t("en direct"),
    reads: t(
      "état et temps restant du programme, porte, marche et arrêt, température du four, programme en cours, fin de programme"
    ),
    writes: t("marche et arrêt, programme à lancer, arrêt du programme"),
    note: t(
      "Lave-linge, sèche-linge, lave-vaisselle, fours, hottes, réfrigérateurs et machines à café Bosch, Siemens, Neff, Gaggenau et Constructa. Pour lancer un programme, activez le démarrage à distance sur l'appareil. Home Connect limite à 1000 appels par jour : Breezone suit les appareils par leurs événements."
    ),
  },
  lg_thinq: {
    icon: WashingMachine,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API ThinQ Connect de LG, avec un jeton d'accès personnel du compte ThinQ"
    ),
    every: t("toutes les minutes"),
    reads: t(
      "climatiseurs, purificateurs, ventilateurs et déshumidificateurs ; programme et temps restant des lave-linge, sèche-linge, lave-vaisselle, fours et robots ; températures et portes des réfrigérateurs"
    ),
    writes: t(
      "marche et arrêt, mode et consigne des climatiseurs, vitesse et mode des purificateurs, ventilateurs et déshumidificateurs"
    ),
    note: t(
      "Sur connect-pat.lgthinq.com, connectez-vous avec le compte de l'application LG ThinQ, créez un jeton avec toutes les autorisations et collez-le ici. Les appareils que Breezone ne sait pas encore piloter sont listés dans le diagnostic du module."
    ),
  },
  webos: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale du téléviseur (port 3001) : ajouté en l'acceptant sur son écran, sans compte LG"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "allumé ou en veille, volume, son coupé, entrée, application, chaîne, listes des entrées et des applications"
    ),
    writes: t(
      "extinction, volume, son coupé, entrée, application à lancer, touches de la télécommande"
    ),
    note: t(
      "Le téléviseur éteint ne répond plus : il apparaît en veille, et Breezone le rallume par le réseau (Wake-on-LAN). Activez « LG Connect Apps » et « Allumer via le Wi-Fi » (ou « Mobile TV On ») dans les réglages réseau du téléviseur."
    ),
  },
  samsungtv: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale du téléviseur (ports 8001, 8002 et 9197) : ajouté en l'autorisant sur son écran, sans compte Samsung"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "allumé ou en veille, volume, son coupé, application en cours, liste des applications"
    ),
    writes: t(
      "extinction, volume, son coupé, entrée HDMI, application à lancer, touches de la télécommande"
    ),
    note: t(
      "Le téléviseur ne dit pas quelle entrée il affiche. Breezone le rallume par le réseau (Wake-on-LAN) : activez « Allumer avec le mobile » dans ses réglages réseau. Si la demande d'autorisation n'apparaît pas ou revient à chaque fois : Réglages › Général › Gestionnaire de périphériques externes › Gestionnaire de connexion des périphériques, « Notification d'accès » sur « Première fois seulement »."
    ),
  },
  androidtv: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Service de télécommande d'Android TV (ports 6466 et 6467, comme l'application Google TV) : appairé avec le code affiché sur le téléviseur, sans compte Google"
    ),
    every: t("toutes les 5 s"),
    reads: t("allumé ou en veille, volume, son coupé, application en cours"),
    writes: t(
      "marche et arrêt, volume, son coupé, application à lancer, touches de la télécommande"
    ),
    note: t(
      "Le téléviseur ne dit pas quelle entrée il affiche, ni la liste de ses applications : Breezone propose les plus courantes. En veille profonde il n'est plus joignable : pour le rallumer depuis Breezone, gardez son service réseau actif en veille (TCL : Réglages › Système › Alimentation › « Service sans écran »)."
    ),
  },
  appletv: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Lien « Companion » de l'Apple TV (celui de la télécommande de l'iPhone), sur le réseau local : appairée avec le code à 4 chiffres qu'elle affiche, sans compte Apple"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "allumée ou en veille, volume (téléviseur ou ampli en HDMI-CEC), applications installées"
    ),
    writes: t(
      "allumage et mise en veille, volume, application à ouvrir, touches de la télécommande"
    ),
    note: t(
      "Lancez la recherche réseau : l'Apple TV affiche un code à saisir. Si elle n'est pas proposée, autorisez l'accès à tout le monde sur le réseau (Réglages › AirPlay et HomeKit). Ce qui est en cours de lecture n'est pas encore lu."
    ),
  },
  wiz: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des appareils WiZ (UDP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, blanc et couleur des ampoules, scène en cours, puissance des prises, vitesse et sens des ventilateurs"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc, couleur et scène, vitesse et sens des ventilateurs"
    ),
    note: t(
      "Les ampoules Philips Smart Wi-Fi et les autres marques équipées de WiZ fonctionnent aussi. Donnez une adresse fixe à l'appareil dans la box."
    ),
  },
  homewizard: {
    icon: Gauge,
    tone: "bg-success/15 text-success",
    connection: t(
      "API locale de HomeWizard Energy : à activer dans l'application, sans compte"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "puissance par phase, énergie importée et exportée, gaz et eau du compteur communicant, consommation d'eau, état de l'Energy Socket"
    ),
    writes: t("marche et arrêt de l'Energy Socket"),
    note: t(
      "Dans l'application HomeWizard Energy : Réglages › Compteurs › le compteur › API locale."
    ),
  },
  heos: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Protocole local HEOS (port 1255), sans compte : un seul appareil donne toutes les enceintes HEOS de la maison"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album ou station, source, enceintes qui jouent ensemble, favoris HEOS"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, jouer un favori, jouer avec une autre enceinte ou seule"
    ),
    note: t(
      "Les favoris viennent du compte HEOS connecté dans l'application HEOS. Un ampli Denon ou Marantz avec HEOS apparaît aussi dans le module Denon · Marantz, pour sa marche, son entrée et sa télécommande."
    ),
  },
  denonavr: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale de l'ampli-tuner : sans compte"),
    every: t("toutes les 5 s"),
    reads: t(
      "marche ou veille, volume, son coupé, entrée en cours et entrées utilisées (avec leurs noms)"
    ),
    writes: t("marche et veille, volume, son coupé, entrée"),
    note: t(
      "Zone principale seulement. L'ampli apparaît avec les téléviseurs, avec sa télécommande."
    ),
  },
  roku: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale du Roku (ECP, port 8060) : sans compte"),
    every: t("toutes les 5 s"),
    reads: t(
      "allumé ou en veille (téléviseurs), chaîne ou entrée en cours, listes des chaînes et des entrées"
    ),
    writes: t(
      "allumage et extinction des téléviseurs, chaîne à lancer, entrée, touches de la télécommande"
    ),
    note: t(
      "Si le Roku refuse : Paramètres › Système › Paramètres système avancés › Contrôle par les applications mobiles › Accès réseau : Par défaut. Le volume se règle par les touches."
    ),
  },
  yeelight: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale Yeelight (« Contrôle LAN » à activer dans l'application) : sans compte"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, blanc et couleur, lumière d'ambiance des plafonniers"
    ),
    writes: t("marche et arrêt, intensité, blanc et couleur"),
    note: t(
      "Dans l'application Yeelight : l'appareil › Réglages › Contrôle LAN. Donnez-lui une adresse fixe dans la box."
    ),
  },
  fronius: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Solar API locale de l'onduleur ou du Datamanager : aucun compte Solar.web nécessaire"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "puissance et production de chaque onduleur, puissance échangée avec le réseau, charge et puissance de la batterie"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Sur un GEN24 ou un Tauro, la Solar API doit être activée dans l'interface web de l'onduleur (Communication › Solar API)."
    ),
  },
  enphase: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Passerelle IQ Gateway (Envoy) sur le réseau local ; à partir du micrologiciel 7, avec le jeton que le compte Enlighten donne une fois"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "production, puissance de chaque micro-onduleur, puissance et énergie échangées avec le réseau, consommation, charge et puissance des batteries IQ"
    ),
    writes: t("réserve de secours des batteries"),
    note: t(
      "Un compte avec double authentification ne peut pas donner de jeton à Breezone : collez un jeton obtenu sur entrez.enphaseenergy.com. Le réseau et la consommation demandent les pinces de mesure de la passerelle Metered."
    ),
  },
  sunspec: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Modbus TCP sur le réseau local (port 502), registres SunSpec : aucun compte"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "production et énergie de l'onduleur, chaque entrée de panneaux, puissance et énergies du compteur, charge et puissance de la batterie"
    ),
    writes: t("réserve de la batterie"),
    note: t(
      "Activez Modbus TCP (SunSpec) dans l'onduleur : Fronius › Communication › Modbus, SolarEdge par SetApp, SMA par son interface (numéro d'esclave 126). Le compteur Fronius répond sur le numéro 200."
    ),
  },
  lifx: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Protocole local LIFX (UDP 56700) : sans compte LIFX"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, blanc et couleur des lumières, état des relais des interrupteurs"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur avec fondu, relais des interrupteurs"
    ),
    note: t(
      "Rubans, Beam et Tile prennent une seule couleur pour toute leur longueur."
    ),
  },
  twinkly: {
    icon: Sparkles,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des lumières Twinkly : sans compte"),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, intensité, couleur, effet en cours parmi ceux enregistrés"
    ),
    writes: t(
      "marche et arrêt, intensité, une couleur pour toute la guirlande, effet enregistré"
    ),
    note: t(
      "Les effets se créent et s'enregistrent dans l'application Twinkly ; Breezone les rejoue."
    ),
  },
  nanoleaf: {
    icon: Hexagon,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale du contrôleur (port 16021) : appairage par le bouton marche, sans compte"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, intensité, blanc, couleur, effet en cours parmi ceux enregistrés"
    ),
    writes: t(
      "marche et arrêt, intensité avec fondu, blanc, couleur, effet enregistré"
    ),
    note: t(
      "Pour l'ajouter : maintenir le bouton marche du contrôleur 5 à 7 secondes, puis cliquer sur « Ajouter » dans les 30 secondes."
    ),
  },
  tesla_wall_connector: {
    icon: PlugZap,
    tone: "bg-success/15 text-success",
    connection: t("API locale du Wall Connector (Wi-Fi) : sans compte Tesla"),
    every: t("toutes les 15 s"),
    reads: t(
      "puissance par phase, énergie totale, état de la charge, véhicule branché, énergie de la session"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "La charge se pilote depuis la voiture ou l'application Tesla : le Wall Connector ne la laisse pas piloter sur le réseau local."
    ),
  },
  musiccast: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale Yamaha Extended Control : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et veille, volume, sourdine, entrée et morceau en cours, zone par zone"
    ),
    writes: t(
      "marche et veille, volume, sourdine, entrée, lecture et pause, morceau suivant ou précédent"
    ),
    note: t(
      "Les noms d'entrées donnés dans l'application MusicCast sont repris."
    ),
  },
  daikin: {
    icon: AirVent,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale de l'adaptateur Wi-Fi BRP069 : sans compte"),
    every: t("toutes les 30 s"),
    reads: t(
      "marche, mode, consigne, température et humidité de la pièce, ventilation, compresseur en marche"
    ),
    writes: t("marche et arrêt, mode, consigne, ventilation"),
    note: t(
      "Les climatiseurs reliés à l'application Daikin Onecta (adaptateurs depuis 2021) n'ont plus d'API locale."
    ),
  },
  magichome: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des appareils Magic Home (TCP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, couleur, blancs chaud et froid, effet en cours, état des prises"
    ),
    writes: t(
      "marche et arrêt, intensité, couleur, température de blanc, effets intégrés"
    ),
    note: t(
      "Contrôleurs de rubans, ampoules et prises vendus avec l'appli Magic Home (LEDENET, Zengge, et beaucoup d'autres marques). Les rubans adressables et les ampoules les plus récentes ne sont pas encore pris en charge. Donnez une adresse fixe à l'appareil dans la box."
    ),
  },
  wemo: {
    icon: Plug,
    tone: "bg-success/15 text-success",
    connection: t("API locale des appareils WeMo (UPnP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité des variateurs, puissance et énergie de l'Insight"
    ),
    writes: t("marche et arrêt, intensité des variateurs"),
    note: t(
      "Prises, interrupteurs et variateurs Belkin WeMo déjà installés avec l'appli WeMo. Les cafetières, humidificateurs, détecteurs et le pont de lampes ne sont pas pris en charge."
    ),
  },
  bond: {
    icon: Fan,
    tone: "bg-cool/15 text-cool",
    connection: t("API locale du Bond Bridge, appairé après l'avoir rebranché"),
    every: t("toutes les 15 s"),
    reads: t(
      "marche, vitesse et sens des ventilateurs, lumières et leur intensité, ouverture des stores, marche des cheminées"
    ),
    writes: t(
      "marche, vitesse et sens des ventilateurs, lumières, ouverture et arrêt des stores, cheminées"
    ),
    note: t(
      "Les appareils doivent déjà être ajoutés dans l'appli Bond. Le Bridge suit les ordres qu'il envoie et ceux de la télécommande qu'il entend : un appareil commandé autrement peut être affiché à tort."
    ),
  },
  gree: {
    icon: AirVent,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale du module Wi-Fi Gree (UDP chiffré) : sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t("marche, mode, consigne, température de la pièce, ventilation"),
    writes: t("marche, mode, consigne, ventilation"),
    note: t(
      "Climatiseurs Gree et marques au même module Wi-Fi (Cooper & Hunter, Sinclair, Tosot, Ekokai…), déjà connectés au Wi-Fi avec l'appli Gree+ ou EWPE Smart. Donnez une adresse fixe à l'unité dans la box."
    ),
  },
  heatzy: {
    icon: Flame,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Cloud de Heatzy, avec le compte de l'appli Heatzy (Réglages › Comptes et services)"
    ),
    every: t("toutes les minutes"),
    reads: t("mode de chaque radiateur, planning, température de la pièce"),
    writes: t("mode (Confort, Éco, Hors-gel, Arrêt…) et retour au planning"),
    note: t(
      "Boîtiers Heatzy Pilote et radiateurs Glow, Onyx, Shine, Bloom déjà installés avec l'appli Heatzy. Heatzy n'a pas d'interface locale : ses boîtiers passent par son cloud."
    ),
  },
  ecovacs: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Cloud d'Ecovacs, avec le compte de l'appli Ecovacs Home (Réglages › Comptes et services)"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "état, batterie, puissance d'aspiration, erreur, surface et durée du nettoyage"
    ),
    writes: t(
      "lancer, mettre en pause, arrêter, renvoyer à la base, localiser, puissance d'aspiration"
    ),
    note: t(
      "Aspirateurs Deebot de l'appli Ecovacs Home (T8 à T30, X1 à X8, N8 à N30, OZMO, Ultra…). Les tondeuses GOAT, les plus anciens Deebot et le nettoyage pièce par pièce viendront plus tard."
    ),
  },
  roborock: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Réseau local (TCP 58867), avec la clé que le compte Roborock donne une fois (Réglages › Comptes et services) ; les robots s'annoncent sur le port UDP 58866"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "état, batterie, puissance d'aspiration, erreur, surface et durée du dernier nettoyage"
    ),
    writes: t(
      "lancer, mettre en pause, arrêter, renvoyer à la base, localiser, puissance d'aspiration"
    ),
    note: t(
      "Aspirateurs de l'appli Roborock (S5 à S8, Q5 à Q8, Qrevo, Saros). Les laveurs de sols, les Q7 et Q10, les robots de l'appli Mi Home et le nettoyage pièce par pièce viendront plus tard."
    ),
  },
  switchbot: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API officielle de SwitchBot, avec le jeton et la clé secrète du compte (Réglages › Comptes et services)"
    ),
    every: t("toutes les minutes, moins souvent au-delà de 5 appareils"),
    reads: t(
      "marche et arrêt et puissance des prises, position des rideaux et stores, température, humidité et CO₂, ouverture, mouvement, fuite d'eau, lumières, serrures"
    ),
    writes: t(
      "marche et arrêt, position et arrêt des rideaux, intensité, blanc et couleur, verrouillage et déverrouillage"
    ),
    note: t(
      "SwitchBot limite à 10 000 appels par jour : chaque appareil est lu au rythme que cela permet. Les appareils doivent avoir leur service cloud activé dans l'appli ; la commande en Bluetooth direct viendra plus tard."
    ),
  },
  meross: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "HTTP local des appareils Meross, avec la clé du compte Meross (Réglages › Comptes et services) ou saisie ici : le cloud ne sert qu'à donner cette clé"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt de chaque prise, puissance, tension et intensité des prises qui les mesurent, état, intensité, blanc et couleur des lumières, position des volets, porte de garage ouverte ou fermée"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, ouverture et fermeture de la porte de garage"
    ),
    note: t(
      "Prises, multiprises, interrupteurs, ampoules, volets roulants et portes de garage Meross en Wi-Fi. Les thermostats et les appareils reliés au hub Meross viendront ensuite."
    ),
  },
  xiaomi: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Protocole local miIO (UDP 54321), chiffré avec le jeton du compte Xiaomi (Réglages › Comptes et services) ou saisi ici ; la description de chaque modèle vient de miot-spec.org, une fois"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, puissance des prises qui la mesurent, intensité, blanc et couleur des lumières, vitesse, mode et oscillation des ventilateurs et purificateurs, position des rideaux, température, humidité, CO₂ et PM2,5"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur, vitesse, mode et oscillation, position et arrêt des rideaux"
    ),
    note: t(
      "Appareils Xiaomi en Wi-Fi qui suivent la spécification MIoT (la plupart depuis 2019). Les capteurs Bluetooth et Zigbee passent par une passerelle et viendront ensuite ; les lumières Yeelight ont aussi leur propre module."
    ),
  },
  govee: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale de Govee (UDP), sans compte : la lumière répond sur le port 4002 du serveur"
    ),
    every: t("toutes les 10 s"),
    reads: t("marche et arrêt, intensité, blanc ou couleur"),
    writes: t("marche et arrêt, intensité, blanc, couleur"),
    note: t(
      "Activez « Contrôle LAN » dans les réglages de la lumière (application Govee Home) et donnez son adresse IP, affichée dans les infos de l'appareil. La recherche sur le réseau ne la trouve pas encore. Breezone doit pouvoir recevoir sur le port UDP 4002."
    ),
  },
  elgato: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des lumières Elgato : sans compte"),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, intensité, blanc des Key Light, couleur du Light Strip"
    ),
    writes: t("marche et arrêt, intensité, blanc, couleur"),
    note: t(
      "Key Light, Key Light Air, Key Light Mini, Ring Light et Light Strip déjà connectés au Wi-Fi avec l'appli Control Center."
    ),
  },
  wled: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API JSON locale du contrôleur WLED : sans compte ni mot de passe"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "marche et arrêt, intensité, couleur et blanc du ruban et de chaque segment, effet, palette et préréglage en cours"
    ),
    writes: t(
      "marche et arrêt, intensité, couleur, blanc, effet, palette et préréglage"
    ),
    note: t(
      "Avec plusieurs segments, chacun devient une lumière. Les effets, palettes et préréglages se créent dans l'interface de WLED."
    ),
  },
  broadlink: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "UDP local chiffré, sans compte Broadlink : trouvé par la recherche réseau"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt des prises et multiprises, puissance (SP2, SP3S, SP4), température et humidité (A1, RM pro, RM4 avec son câble)"
    ),
    writes: t(
      "marche et arrêt, codes infrarouges et radio des télécommandes RM"
    ),
    note: t(
      "Les codes s'apprennent ici, rangés par appareil (téléviseur, ventilateur…) : infrarouge sur tous les RM, radio aussi sur les RM pro et RM4 pro. Ceux appris ailleurs s'importent (fichier JSON, codes en base64). Un appareil verrouillé dans l'application Broadlink refuse Breezone : désactivez « Verrouiller l'appareil »."
    ),
  },
  anker: {
    icon: PlugZap,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Modbus TCP en local (port 502), à activer dans l'application Anker : appareil › réglages › « Three-Party Control Settings »"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "prise : état, puissance, tension, intensité et énergie ; compteur : puissance (par phase en triphasé), énergie soutirée et injectée, second jeu de pinces s'il est utilisé"
    ),
    writes: t("marche et arrêt de la prise"),
    note: t(
      "Smart Plug Gen 2 et Smart Meter Gen 2 seulement. La SolarBank n'a pas d'accès local : elle passe par le cloud d'Anker."
    ),
  },
  tydom: {
    icon: Blinds,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "WebSocket local de la passerelle Tydom (adresse MAC et mot de passe de la passerelle) : le cloud Delta Dore ne sert qu'à donner ce mot de passe, s'il n'est pas saisi"
    ),
    every: t("toutes les 30 s, et dès que la passerelle signale un changement"),
    reads: t("position des volets et stores, état et intensité des lumières"),
    writes: t(
      "ouverture, fermeture et arrêt des volets, marche, arrêt et intensité des lumières"
    ),
    note: t(
      "Le mot de passe est celui de la passerelle, pas celui du compte Delta Dore. Il n'est souvent sur aucune étiquette : laissez-le vide et connectez le compte Delta Dore (Réglages › Comptes et services), qui le donne. Les autres appareils (alarme, chauffage, capteurs…) apparaissent dans le diagnostic du module, pour être pris en charge ensuite."
    ),
  },
  tplink: {
    icon: Plug,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Protocole local des prises et ampoules TP-Link (Kasa, Tapo) : le compte TP-Link sert seulement à ouvrir la session locale, rien ne passe par le cloud"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "état des prises et des multiprises voie par voie, intensité et couleur des ampoules, puissance et énergie du jour"
    ),
    writes: t("marche et arrêt, intensité, température de blanc et couleur"),
    note: t(
      "Les Tapo et les Kasa récentes demandent l'adresse e-mail et le mot de passe du compte TP-Link (celui de l'application) : ils restent chiffrés sur le serveur."
    ),
  },
  unifiprotect: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API d'intégration de la console UniFi sur le réseau local, avec une clé d'API ; événements reçus aussitôt"
    ),
    every: t("toutes les 10 s, et dès qu'un événement arrive"),
    reads: t(
      "image de chaque caméra, en ligne ou non, mouvement et ce qui a été vu (personne, véhicule, animal, colis), coups de sonnette ; détecteur des projecteurs ; portes et fenêtres, mouvement, température, humidité, luminosité et fuites des capteurs"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Créez la clé dans UniFi OS › Paramètres › Control Plane › Intégrations (Protect 5.3 ou plus). Le direct vidéo viendra plus tard ; un coup de sonnette sert dans les automatismes comme l'appui d'un bouton."
    ),
  },
  reolink: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de la caméra ou du NVR Reolink, avec son identifiant : aucun compte Reolink nécessaire"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "chaque caméra : mouvement et ce qui l'a causé (personne, véhicule, animal), coups de sonnette, image"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Un coup de sonnette Reolink est un appui de bouton : il peut déclencher un automatisme."
    ),
  },
  generic_camera: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "L'URL du flux RTSP et/ou de l'image fixe de la caméra, sur le réseau local, avec son identifiant (Basic ou Digest, selon ce que la caméra demande)"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "l'image de la caméra, si elle répond, et le direct quand un flux est donné (ouvert seulement pendant qu'on le regarde)"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Une source par caméra, avec au moins une des deux URL. Hikvision : rtsp://…:554/Streaming/Channels/101 et /ISAPI/Streaming/channels/101/picture ; Dahua : /cgi-bin/snapshot.cgi ; Axis : /axis-cgi/jpg/image.cgi. Créez de préférence un utilisateur en lecture seule sur la caméra."
    ),
  },
  forecast_solar: {
    icon: CloudSun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Service en ligne Forecast.Solar, réglé dans Réglages › Comptes et services : la prévision de production selon la météo"
    ),
    every: t("toutes les 30 min"),
    reads: t(
      "puissance prévue maintenant, production prévue aujourd'hui, restant à produire et demain"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Ses panneaux (puissance, inclinaison, orientation) se règlent dans Comptes et services ; la prévision est faite pour la ville de l'installation."
    ),
  },
}

function Tile({
  label,
  value,
  sub,
}: {
  label: string
  value: ReactNode
  sub?: string
}) {
  return (
    <div className="rounded-2xl bg-muted/60 px-3 py-2.5">
      <div className="text-xs text-muted-foreground">{label}</div>
      <div className="font-medium">{value}</div>
      {sub && <div className="text-xs text-muted-foreground">{sub}</div>}
    </div>
  )
}

function ModuleHead({
  icon,
  tone,
  name,
  sub,
  actions,
  onRename,
}: {
  icon: ReactNode
  tone: string
  name: string
  sub: string
  actions?: ReactNode
  /** Makes the name editable (a pencil beside it). */
  onRename?: (name: string) => void
}) {
  const [draft, setDraft] = useState<string | null>(null)
  const save = () => {
    const next = draft?.trim()
    if (next && next !== name) onRename?.(next)
    setDraft(null)
  }
  const title =
    draft !== null ? (
      <form
        className="flex items-center gap-1.5"
        onSubmit={(e) => {
          e.preventDefault()
          save()
        }}
      >
        <Input
          autoFocus
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && setDraft(null)}
          aria-label={t("Nom du module")}
          className="h-9 max-w-xs font-heading text-lg font-semibold"
        />
        <Button type="submit" size="icon" aria-label={t("Enregistrer")}>
          <Check />
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label={t("Annuler")}
          onClick={() => setDraft(null)}
        >
          <X />
        </Button>
      </form>
    ) : (
      <h2 className="flex items-center gap-2 font-heading text-xl font-semibold">
        {name}
        {onRename && (
          <button
            type="button"
            onClick={() => setDraft(name)}
            aria-label={t("Renommer « {name} »", { name })}
            className="text-muted-foreground hover:text-foreground"
          >
            <Pencil className="size-4" />
          </button>
        )}
      </h2>
    )
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <div className="flex min-w-0 items-center gap-3">
        <span
          className={cn(
            "grid size-11 shrink-0 place-items-center rounded-2xl",
            tone
          )}
        >
          {icon}
        </span>
        <div className="min-w-0">
          {title}
          <div className="text-sm text-muted-foreground">{sub}</div>
        </div>
      </div>
      {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
    </div>
  )
}

/** Who sets the charging current: Breezone, or the charger's own dynamic mode. */
function CurrentOwner({ charger }: { charger: DeviceView }) {
  const qc = useQueryClient()
  const set = useMutation({
    mutationFn: (on: boolean) =>
      api.act(charger.id, "ev.charger", "set_auto_limit", { on }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const auto = charger.state?.auto_limit === true
  const choices = [
    {
      on: false,
      icon: Home,
      title: "Breezone",
      text: t(
        "Breezone désactive le mode dynamique de la borne et règle lui-même l'intensité."
      ),
    },
    {
      on: true,
      icon: PlugZap,
      title: t("La borne (mode dynamique V2C)"),
      text: t(
        "Breezone ne fait que lire : utile si la borne a déjà sa pince de mesure et que ses réglages vous conviennent."
      ),
    },
  ]
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Qui règle l'intensité ?")}</CardTitle>
        <CardDescription>
          {t(
            "La Trydan a son propre mode solaire (« dynamique ») : un seul des deux doit piloter."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-2.5 sm:grid-cols-2">
        {choices.map((c) => (
          <button
            key={c.title}
            type="button"
            role="radio"
            aria-checked={auto === c.on}
            disabled={set.isPending || !charger.available}
            onClick={() => auto !== c.on && set.mutate(c.on)}
            className={cn(
              "flex flex-col items-start gap-1.5 rounded-2xl border p-3.5 text-left transition-colors disabled:opacity-60",
              auto === c.on
                ? "border-transparent bg-primary/12 ring-2 ring-primary"
                : "hover:bg-muted/60"
            )}
          >
            <c.icon
              className={cn(
                "size-5",
                auto === c.on ? "text-primary" : "text-muted-foreground"
              )}
            />
            <b className="text-sm">{c.title}</b>
            <span className="text-xs text-muted-foreground">{c.text}</span>
          </button>
        ))}
      </CardContent>
    </Card>
  )
}

/** The devices of a source, and the map of its network when it has one. */
function WithNetwork({
  gateway,
  devices,
  children,
}: {
  gateway?: DeviceView
  devices: DeviceView[]
  children: ReactNode
}) {
  if (!gateway) return children
  return (
    <Tabs defaultValue="devices" className="gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <TabsList>
          <TabsTrigger value="devices">{t("Appareils")}</TabsTrigger>
          <TabsTrigger value="network">{t("Réseau")}</TabsTrigger>
        </TabsList>
        <AddNetworkDevice gateway={gateway} />
      </div>
      <TabsContent value="devices">{children}</TabsContent>
      <TabsContent value="network" className="grid gap-4">
        {holdsThread(gateway) && <ThreadCard />}
        <NetworkView gateway={gateway} devices={devices} />
      </TabsContent>
    </Tabs>
  )
}

function SourceDetail({
  source,
  devices,
  all,
  rooms,
  onSearch,
}: {
  source: SourceView
  devices: DeviceView[]
  all: DeviceView[]
  rooms: Room[]
  onSearch: () => void
}) {
  const manifestOf = useManifests()
  const qc = useQueryClient()
  const refresh = useMutation({
    mutationFn: () => api.refreshSource(source.id),
    onSuccess: (s) => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      if (s.status.state === "online")
        toast.success(t("« {name} » répond", { name: s.name }))
      else toast.error(s.status.last_error ?? t("Injoignable"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const known = typeof source.config.device_id === "string"
  const locate = useMutation({
    mutationFn: () => api.locateSource(source.id),
    onSuccess: (s) => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      if (s.moved)
        toast.success(
          t("« {name} » retrouvé à {host}", {
            name: s.name,
            host: String(s.config.host),
          })
        )
      else if (s.status.state === "online")
        toast.success(
          t("« {name} » répond à la même adresse", { name: s.name })
        )
      else if (s.seen?.paired === false)
        toast.error(
          t(
            "« {name} » s'annonce comme non appairé : il a été réinitialisé. Retirez ce module, puis appairez-le de nouveau avec son code.",
            { name: s.name }
          )
        )
      else if (s.seen)
        toast.error(
          t(
            "« {name} » s'annonce bien à {host} mais refuse les connexions : redémarrez-le (coupure de courant), puis réessayez.",
            { name: s.name, host: s.seen.host }
          )
        )
      else
        toast.error(t("« {name} » introuvable sur le réseau", { name: s.name }))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const remove = useMutation({
    mutationFn: () => api.deleteSource(source.id),
    onSuccess: () => {
      toast.success(t("« {name} » retiré", { name: source.name }))
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // The raw answers of the hardware, as a file to send for support.
  const diagnostic = useMutation({
    mutationFn: () => api.sourceDiagnostic(source.id),
    onSuccess: (data) => {
      const blob = new Blob([JSON.stringify(data, null, 2)], {
        type: "application/json",
      })
      const a = document.createElement("a")
      a.href = URL.createObjectURL(blob)
      a.download = `breezone-diagnostic-${source.driver}-${source.id}.json`
      a.click()
      URL.revokeObjectURL(a.href)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const takeRooms = useMutation({
    mutationFn: () => api.takeRooms(source.id),
    onSuccess: (r) => {
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["rooms"] })
      toast.success(
        r.placed === 0 && r.created.length === 0
          ? t("Tous les objets ont déjà une pièce")
          : t("{placed} objet(s) rangé(s), {created} pièce(s) créée(s)", {
              placed: r.placed,
              created: r.created.length,
            })
      )
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const d = DRIVER[source.driver]
  const Icon = d?.icon ?? Zap
  const host = typeof source.config.host === "string" ? source.config.host : ""
  // Reached through its maker's cloud, by a linked account: no address of its own.
  // Set in Settings › Accounts and services: a linked account, or an online service.
  const manifest = manifestOf(source.driver)
  const cloud = withAccount(manifest)
  const charger = devices.find((x) => x.traits.includes("ev.charger@1"))
  const mesh = devices.find((x) => x.traits.includes("network.mesh@1"))
  // A module that reaches no address of its own (a camera by its URLs, a table of ambience).
  const addressed =
    cloud || (manifest?.config ?? []).some((f) => f.name === "host")
  const rename = useMutation({
    mutationFn: (name: string) =>
      api.updateSource(source.id, {
        driver: source.driver,
        name,
        enabled: source.enabled,
        config: source.config,
      }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["sources"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <>
      <ModuleHead
        icon={<Icon className="size-5" />}
        tone={d?.tone ?? "bg-muted text-muted-foreground"}
        name={source.name}
        onRename={(name) => rename.mutate(name)}
        sub={[
          modelDetail(source),
          devices.length === 1
            ? t("1 appareil")
            : t("{n} appareils", { n: devices.length }),
        ]
          .filter(Boolean)
          .join(" · ")}
        actions={
          <Confirm
            title={t("Retirer « {name} » ?", { name: source.name })}
            description={t(
              "Ses appareils disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié."
            )}
            onConfirm={() => remove.mutate()}
          >
            <Button variant="outline" className="text-destructive">
              <Trash2 /> {t("Retirer")}
            </Button>
          </Confirm>
        }
      />
      <Card className="rounded-3xl">
        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
          <div>
            <CardTitle>{t("Connexion")}</CardTitle>
            {d && <CardDescription>{d.connection}</CardDescription>}
          </div>
          <StateBadge status={source.status} />
        </CardHeader>
        <CardContent className="grid gap-4">
          <div className="grid gap-1.5">
            {addressed && (
              <span className="text-xs text-muted-foreground">
                {cloud ? t("Compte ou service") : t("Adresse IP ou nom")}
              </span>
            )}
            <div className="flex flex-wrap gap-2">
              {!addressed ? null : cloud ? (
                <Button asChild variant="outline" className="flex-1">
                  <Link to="/settings?tab=accounts">
                    <Cloud /> {t("Réglages › Comptes et services")}
                  </Link>
                </Button>
              ) : (
                <>
                  <span className="tabular min-w-40 flex-1 rounded-2xl bg-muted/60 px-3 py-2 font-mono text-sm text-primary">
                    {host || "–"}
                  </span>
                  <Button
                    variant="outline"
                    disabled={locate.isPending}
                    onClick={() => (known ? locate.mutate() : onSearch())}
                  >
                    {locate.isPending ? (
                      <Loader2 className="animate-spin" />
                    ) : (
                      <Search />
                    )}
                    {t("Rechercher")}
                  </Button>
                </>
              )}
              <Button
                variant="outline"
                onClick={() => refresh.mutate()}
                disabled={refresh.isPending}
              >
                <RefreshCw
                  className={refresh.isPending ? "animate-spin" : ""}
                />{" "}
                {t("Tester")}
              </Button>
              <Button
                variant="outline"
                onClick={() => diagnostic.mutate()}
                disabled={diagnostic.isPending}
                title={t(
                  "Ce que le matériel dit de lui-même, pour comprendre un comportement : sans aucun secret"
                )}
              >
                {diagnostic.isPending ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Download />
                )}
                {t("Diagnostic")}
              </Button>
            </div>
          </div>
          <div className="grid grid-cols-2 gap-2 md:grid-cols-4">
            <Tile label={t("État")} value={STATE_LABEL[source.status.state]} />
            <Tile label={t("Firmware")} value={source.status.firmware ?? "–"} />
            <Tile
              label={t("Dernier relevé")}
              value={relativeTime(source.status.last_seen)}
            />
            <Tile label={t("Relevé")} value={d?.every ?? "–"} />
          </div>
          {source.status.state !== "online" && source.status.last_error && (
            <p className="text-sm text-destructive">
              {source.status.last_error}
            </p>
          )}
        </CardContent>
      </Card>
      <RealtimeCard devices={devices} />
      {charger && <CurrentOwner charger={charger} />}
      {manifest?.cloud && <TwinsCard sourceId={source.id} />}
      {!manifest?.cloud && <IgnoredCard sourceId={source.id} />}
      {!cloud && <ModuleSettingsCard key={source.id} source={source} />}
      {has(manifest, "schedules") && (
        <HardwareSchedulesCard sourceId={source.id} devices={devices} />
      )}
      {mesh && host && <ZigbeeCoordinatorCard host={host} />}
      {manifest?.settings?.map((b, i) => (
        <SettingsBlock key={i} block={b} devices={devices} />
      ))}
      {has(manifest, "unlock") && (
        <RensonKey
          sourceId={source.id}
          unlocked={devices.some((x) => x.state?.sensors === true)}
        />
      )}
      <WithNetwork gateway={mesh} devices={devices}>
        <Card className="rounded-3xl">
          <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
            <div className="grid gap-1.5">
              <CardTitle>{t("Appareils")}</CardTitle>
              <CardDescription>
                {devices.some((x) => x.traits.includes("energy.power@1"))
                  ? t(
                      "Nommez chaque appareil et dites ce que mesure chaque voie : la page Énergie s'en sert."
                    )
                  : t("Nommez chaque appareil et choisissez sa pièce.")}
              </CardDescription>
            </div>
            {has(manifest, "rooms") && devices.length > 0 && (
              <Button
                variant="outline"
                size="sm"
                disabled={takeRooms.isPending}
                onClick={() => takeRooms.mutate()}
              >
                {takeRooms.isPending ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <House />
                )}
                {t("Reprendre les pièces de son application")}
              </Button>
            )}
          </CardHeader>
          <CardContent className="grid gap-2">
            {devices.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                {t("Aucun appareil lu pour l'instant.")}
              </p>
            ) : (
              devices.map((x) => (
                <DeviceRow key={x.id} device={x} devices={all} rooms={rooms} />
              ))
            )}
          </CardContent>
        </Card>
      </WithNetwork>
      {d && (
        <Card className="rounded-3xl">
          <CardHeader>
            <CardTitle>{t("Ce que fait le module")}</CardTitle>
          </CardHeader>
          <CardContent className="grid gap-0 divide-y text-sm">
            <div className="flex gap-4 py-2.5">
              <b className="w-14 shrink-0">{t("Lu")}</b>
              <span className="text-muted-foreground">{d.reads}</span>
            </div>
            <div className="flex gap-4 py-2.5">
              <b className="w-14 shrink-0">{t("Écrit")}</b>
              <span className="text-muted-foreground">{d.writes}</span>
            </div>
          </CardContent>
        </Card>
      )}
      {d?.note && (
        <p className="rounded-2xl border border-dashed px-4 py-3 text-sm text-muted-foreground">
          {d.note}
        </p>
      )}
    </>
  )
}

/** Airzone, built in: its installations and the Airzone account (given by the settings page). */
function AirzoneDetail({ children }: { children: ReactNode }) {
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  // Installations shared by another Breezone server are not reached by this module.
  const installations = (status.data ?? []).filter((i) => !i.node)
  const zones = installations.reduce((n, i) => n + i.zones.length, 0)
  return (
    <>
      <ModuleHead
        icon={<AirVent className="size-5" />}
        tone="bg-heat/15 text-heat"
        name="Airzone"
        sub={[
          t("Confort thermique · intégré à Breezone"),
          installations.length === 1
            ? t("1 installation")
            : t("{n} installations", { n: installations.length }),
          zones ? t("{n} zones", { n: zones }) : null,
        ]
          .filter(Boolean)
          .join(" · ")}
      />
      <div>{children}</div>
    </>
  )
}

/** Finds the supported products on the network; a Shelly is added in one click. */
export function AddModuleDialog({
  open,
  onClose,
}: {
  open: boolean
  onClose: () => void
}) {
  const qc = useQueryClient()
  const [subnet, setSubnet] = useState("")
  const [host, setHost] = useState("")
  const manifestOf = useManifests()
  const existing = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const [, setParams] = useSearchParams()
  const [chosen, setDriver] = useState("")
  const scan = useMutation({
    mutationFn: () => api.scanProducts(subnet.trim() || undefined),
    onError: (e) => toast.error(errorText(e)),
  })
  useEffect(() => {
    if (open && !scan.data && !scan.isPending) scan.mutate()
    // Once per opening.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open])
  const added = (s: SourceView) => {
    toast.success(
      s.status.state === "online"
        ? t("« {name} » ajouté", { name: s.name })
        : t("« {name} » ajouté, mais ne répond pas pour l'instant", {
            name: s.name,
          })
    )
    qc.invalidateQueries({ queryKey: ["sources"] })
    qc.invalidateQueries({ queryKey: ["ui-pages"] })
    qc.invalidateQueries({ queryKey: ["devices"] })
    onClose()
  }
  const add = useMutation({
    mutationFn: (p: {
      driver: string
      name: string
      host: string
      device_id?: string | null
    }) =>
      api.createSource({
        driver: p.driver,
        name: p.name,
        config: p.device_id
          ? { host: p.host, device_id: p.device_id }
          : { host: p.host },
      }),
    onSuccess: (s) => added(s),
    onError: (e) => toast.error(errorText(e)),
  })
  const products = scan.data?.products ?? []
  const drivers = useDrivers()
  // What can be added by its address: the drivers whose source does not come with an account.
  const byAddress = (drivers.data ?? []).filter(
    (d) => !withAccount(manifestOf(d.id))
  )
  const driver = chosen || byAddress[0]?.id || ""
  // The Matter server of the installation does not listen on the local network: no scan finds it.
  const address =
    host.trim() || (driver === "matter" ? "host.docker.internal" : "")
  // A module whose driver asks more than its address (credentials, a key, its panels).
  const [configuring, setConfiguring] = useState<{
    driver: string
    name: string
    host?: string
    device_id?: string | null
    mac?: string | null
    note?: string | null
  } | null>(null)
  const needsMore = (driver: string) =>
    extraFields(drivers.data?.find((d) => d.id === driver)).length > 0
  // A module that reaches no hardware of its own (a table of ambience): added without an address.
  const noAddress = !(
    drivers.data?.find((d) => d.id === driver)?.config ?? []
  ).some((f) => f.name === "host")
  const addPlain = useMutation({
    mutationFn: (p: { driver: string; name: string }) =>
      api.createSource({ driver: p.driver, name: p.name, config: {} }),
    onSuccess: (s) => added(s),
    onError: (e) => toast.error(errorText(e)),
  })
  const configuringInfo = drivers.data?.find(
    (d) => d.id === configuring?.driver
  )
  // A HomeKit accessory being paired, and the code typed.
  const [pairing, setPairing] = useState<FoundProduct | null>(null)
  // Closing the dialog gives up the pairing started: the accessory is free again.
  const pairingHost = pairing?.host
  const pairingDriver = pairing?.driver ?? ""
  useEffect(() => {
    if (!pairingHost) return
    return () => {
      api
        .pairingStep<void>(pairingDriver, "cancel", { host: pairingHost })
        .catch(() => {})
    }
  }, [pairingHost, pairingDriver])
  // A Hue bridge being added (its button to press).
  const [linking, setLinking] = useState<FoundProduct | null>(null)
  const link = useMutation({
    mutationFn: (p: FoundProduct) =>
      api.pairingStep(p.driver, "link", { host: p.host }, p.model),
    onSuccess: (s) => {
      toast.success(t("« {name} » ajouté", { name: s.name }))
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      setLinking(null)
      onClose()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const [code, setCode] = useState("")
  // The code the module asks for: HomeKit's 8 digits unless its manifest says otherwise.
  const pairingCode = pairing
    ? manifestOf(pairing.driver)?.pairing_code
    : undefined
  const codeShape = {
    length: pairingCode?.length ?? 8,
    alphabet: pairingCode?.alphabet ?? "digits",
    placeholder: pairingCode
      ? (pairingCode.alphabet === "hex" ? "A1B2C3D4E5F6" : "1234567890").slice(
          0,
          pairingCode.length
        )
      : "123-45-678",
  }
  const start = useMutation({
    mutationFn: (p: FoundProduct) =>
      api.pairingStep<void>(p.driver, "start", {
        host: p.host,
        flags: p.flags,
      }),
    onError: (e) => {
      toast.error(errorText(e))
      setPairing(null)
    },
  })
  const startPairing = (p: FoundProduct) => {
    setPairing(p)
    setCode("")
    start.mutate(p)
  }
  const pair = useMutation({
    mutationFn: (p: FoundProduct) =>
      api.pairingStep(
        p.driver,
        "finish",
        { host: p.host, code, flags: p.flags },
        p.model
      ),
    onSuccess: (s) => {
      toast.success(t("« {name} » appairé", { name: s.name }))
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      setPairing(null)
      onClose()
    },
    onError: (e, p) => {
      toast.error(errorText(e))
      // The accessory ends the pairing on a wrong code: a new one starts (and shows a new code).
      startPairing(p)
    },
  })

  // Its module comes from the library: installed first, then the search runs again and offers to
  // add it as the other products.
  const installing = useMutation({
    mutationFn: (p: FoundProduct) =>
      api.installModule(p.driver, p.install?.repository),
    onSuccess: (m) => {
      toast.success(
        t("Module {name} installé", { name: m.manifest.name[lang()] })
      )
      qc.invalidateQueries({ queryKey: ["modules"] })
      qc.invalidateQueries({ queryKey: ["drivers"] })
      scan.mutate()
    },
    onError: (e) => toast.error(errorText(e)),
  })

  const action = (p: FoundProduct) => {
    if (p.added) return <Badge variant="secondary">{t("Déjà ajouté")}</Badge>
    if (p.install)
      return (
        <Button
          size="sm"
          disabled={installing.isPending}
          onClick={() => installing.mutate(p)}
        >
          {installing.isPending ? (
            <Loader2 className="animate-spin" />
          ) : (
            <Download />
          )}
          {p.install.official
            ? t("Installer le module")
            : t("Installer (non officiel · {name})", {
                name: p.install.repository_name,
              })}
        </Button>
      )
    if (p.brand === "airzone")
      return (
        <span className="text-xs text-muted-foreground">
          {t("Module Airzone")}
        </span>
      )
    // Hardware read through a linked account (an Ecometer): added with the account.
    if (withAccount(manifestOf(p.driver)))
      return (
        <Button asChild size="sm" variant="outline">
          <Link to="/settings?tab=accounts" onClick={onClose}>
            <Cloud /> {t("Comptes et services")}
          </Link>
        </Button>
      )
    if (manifestOf(p.driver)?.pairing === "code" && !p.supported)
      return <Badge variant="outline">{t("Appairé ailleurs")}</Badge>
    if (!p.supported)
      return <Badge variant="outline">{t("Non pris en charge")}</Badge>
    if (manifestOf(p.driver)?.pairing === "button")
      return (
        <Button
          size="sm"
          variant={linking?.host === p.host ? "secondary" : "default"}
          onClick={() => setLinking(p)}
        >
          <Plus /> {t("Ajouter")}
        </Button>
      )
    if (manifestOf(p.driver)?.pairing === "code")
      return (
        <Button
          size="sm"
          variant={pairing?.host === p.host ? "secondary" : "default"}
          onClick={() => startPairing(p)}
        >
          <Link2 /> {t("Appairer")}
        </Button>
      )
    return (
      <Button
        size="sm"
        variant={configuring?.host === p.host ? "secondary" : "default"}
        disabled={add.isPending}
        onClick={() =>
          needsMore(p.driver)
            ? setConfiguring({
                driver: p.driver,
                name: p.model,
                host: p.host,
                device_id: p.device_id,
                mac: p.mac,
                note: p.note,
              })
            : add.mutate({
                driver: p.driver,
                name: p.model,
                host: p.host,
                device_id: p.device_id,
              })
        }
      >
        <Plus /> {t("Ajouter")}
      </Button>
    )
  }

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{t("Ajouter un module")}</DialogTitle>
          <DialogDescription>
            {t(
              "Breezone cherche sur le réseau les produits qu'il sait piloter : WebServers Airzone, Shelly, bornes V2C Trydan, clés Wi-Fi Hoymiles, micro-onduleurs Deye, prises et compteurs Anker SOLIX, ponts Philips Hue, passerelles Delta Dore Tydom, VMC Renson Healthbox, accessoires HomeKit (Legrand, VELUX…), modules ESPHome et Tasmota, prises Kasa, caméras Reolink et téléviseurs LG, Samsung et Android TV. Serveurs Matter, Zigbee2MQTT et brokers MQTT compris. Les prises et ampoules Tapo s'ajoutent par leur adresse."
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="flex gap-2">
          <Input
            value={subnet}
            placeholder={scan.data?.subnet ?? "192.168.1.0/24"}
            aria-label={t("Réseau")}
            onChange={(e) => setSubnet(e.target.value)}
          />
          <Button
            variant="outline"
            onClick={() => scan.mutate()}
            disabled={scan.isPending}
          >
            {scan.isPending ? <Loader2 className="animate-spin" /> : <Search />}
            {t("Rechercher")}
          </Button>
        </div>
        <div className="grid gap-2">
          {scan.isPending && (
            <p className="text-sm text-muted-foreground">
              {t("Recherche sur le réseau… (quelques secondes)")}
            </p>
          )}
          {scan.data && products.length === 0 && (
            <p className="text-sm text-muted-foreground">
              {t("Aucun produit trouvé sur {subnet}.", {
                subnet: scan.data.subnet,
              })}
            </p>
          )}
          {products.map((p) => (
            <div
              key={`${p.brand}-${p.host}`}
              className="flex flex-wrap items-center gap-3 rounded-2xl border p-3"
            >
              <div className="min-w-0 flex-1">
                <div className="font-medium">{p.model}</div>
                <div className="text-xs text-muted-foreground">
                  {[p.host, p.note].filter(Boolean).join(" · ")}
                </div>
              </div>
              {action(p)}
            </div>
          ))}
          {driver === "zigbee2mqtt" &&
            !existing.data?.some((x) => x.driver === "zigbee2mqtt") && (
              <ZigbeeSetupCard onDone={added} />
            )}
          {driver === "mqtt" && <MqttBrokerCard onDone={added} />}
          {driver === "mqtt" && <ZWaveSetupCard onDone={added} />}
          {configuring && configuringInfo && (
            <AddWithConfig
              key={`${configuring.driver}-${configuring.host ?? ""}`}
              info={configuringInfo}
              name={configuring.name}
              host={configuring.host}
              deviceId={configuring.device_id}
              mac={configuring.mac}
              note={configuring.note}
              onCancel={() => setConfiguring(null)}
              onDone={(s) => {
                add.reset()
                setConfiguring(null)
                added(s)
              }}
            />
          )}
          {linking && (
            <div className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-3">
              <div className="text-sm font-medium">
                {t("Ajouter « {name} »", { name: linking.model })}
              </div>
              <p className="text-xs text-muted-foreground">
                {linking.driver === "hue"
                  ? t(
                      "Appuyez sur le bouton rond, au centre du pont Hue, puis cliquez sur « Ajouter » dans les 30 secondes. Vos lampes, pièces et scènes restent comme dans l'application Hue."
                    )
                  : t(
                      "Cliquez sur « Ajouter », puis acceptez Breezone sur l'écran du téléviseur avec sa télécommande, dans les 30 secondes."
                    )}
              </p>
              <div className="flex flex-wrap gap-2">
                <Button
                  disabled={link.isPending}
                  onClick={() => link.mutate(linking)}
                >
                  {link.isPending ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <Plus />
                  )}
                  {t("Ajouter")}
                </Button>
                <Button variant="ghost" onClick={() => setLinking(null)}>
                  {t("Annuler")}
                </Button>
              </div>
            </div>
          )}
          {pairing && (
            <form
              className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-3"
              onSubmit={(e) => {
                e.preventDefault()
                pair.mutate(pairing)
              }}
            >
              <div className="text-sm font-medium">
                {t("Appairer « {name} » avec Breezone", {
                  name: pairing.model,
                })}
              </div>
              <p className="text-xs text-muted-foreground">
                {pairingCode?.help
                  ? pairingCode.help[lang()]
                  : t(
                      "Saisissez le code HomeKit à 8 chiffres : celui qui vient de s'afficher sur l'écran de l'appareil s'il en a un, sinon celui imprimé sur l'appareil ou sa notice. Rien ne change dans l'application du fabricant : vos équipements restent configurés comme aujourd'hui."
                    )}
              </p>
              {start.isPending ? (
                <div className="flex items-center gap-2 text-sm text-muted-foreground">
                  <Loader2 className="size-4 animate-spin" />
                  {t("Démarrage de l'appairage…")}
                </div>
              ) : (
                <div className="flex flex-wrap gap-2">
                  <Input
                    value={code}
                    autoFocus
                    inputMode={
                      codeShape.alphabet === "hex" ? "text" : "numeric"
                    }
                    autoComplete="off"
                    placeholder={codeShape.placeholder}
                    aria-label={t("Code d'appairage")}
                    className="w-40 font-mono uppercase"
                    onChange={(e) => setCode(e.target.value)}
                  />
                  <Button
                    type="submit"
                    disabled={
                      pair.isPending ||
                      !start.isSuccess ||
                      codeChars(code, codeShape.alphabet).length !==
                        codeShape.length
                    }
                  >
                    {pair.isPending ? (
                      <Loader2 className="animate-spin" />
                    ) : (
                      <Link2 />
                    )}
                    {t("Appairer")}
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    onClick={() => setPairing(null)}
                  >
                    {t("Annuler")}
                  </Button>
                </div>
              )}
            </form>
          )}
        </div>
        <div className="grid gap-2 border-t pt-4">
          <Label htmlFor="module-host">
            {noAddress ? t("Ou sans adresse") : t("Ou par son adresse")}
          </Label>
          {ownPort(manifestOf(driver)) && (
            <p className="text-xs text-muted-foreground">
              {t(
                "Avec son port HomeKit : l'adresse IP, deux-points, puis le port (souvent dans l'application du fabricant, ou trouvé par la recherche)."
              )}
            </p>
          )}
          <div className="flex gap-2">
            <Select value={driver} onValueChange={setDriver}>
              <SelectTrigger className="w-40" aria-label={t("Produit")}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {byAddress.map((d) => (
                  <SelectItem key={d.id} value={d.id}>
                    {d.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            {!noAddress && (
              <Input
                id="module-host"
                value={host || (driver === "matter" ? address : "")}
                placeholder={
                  ownPort(manifestOf(driver))
                    ? "192.168.1.30:5001"
                    : "192.168.1.40"
                }
                onChange={(e) => setHost(e.target.value)}
              />
            )}
            <Button
              variant="outline"
              disabled={
                noAddress
                  ? addPlain.isPending
                  : !address ||
                    add.isPending ||
                    // A HomeKit accessory listens on a port of its own.
                    (ownPort(manifestOf(driver)) && !/:\d+$/.test(address))
              }
              onClick={() => {
                const label =
                  byAddress.find((d) => d.id === driver)?.label ?? driver
                const pairing = manifestOf(driver)?.pairing
                // One more of a module shown as a list (a camera): added in its page.
                if (
                  driver in GROUPS &&
                  (existing.data ?? []).some((x) => x.driver === driver)
                ) {
                  setParams((p) => {
                    const next = new URLSearchParams(p)
                    next.set("tab", "modules")
                    next.set("module", groupId(driver))
                    next.set("add", "1")
                    return next
                  })
                  onClose()
                  return
                }
                if (noAddress) {
                  if (needsMore(driver)) setConfiguring({ driver, name: label })
                  else addPlain.mutate({ driver, name: label })
                  return
                }
                // The bridge's button, or the accessory's code, as when found by the search.
                if (pairing === "button")
                  setLinking(typed(driver, label, address))
                else if (pairing === "code")
                  startPairing(typed(driver, label, address))
                else if (needsMore(driver))
                  setConfiguring({
                    driver,
                    name: label,
                    host: address,
                  })
                else add.mutate({ driver, name: label, host: address })
              }}
            >
              <Plus /> {t("Ajouter")}
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}

/** The family of a kind: a cloud device is only the twin of a local device of the same one. */
function family(kind: string) {
  if (["shutter", "window", "door", "cover"].includes(kind)) return "cover"
  if (["light", "switch.relay"].includes(kind)) return "onoff"
  return kind
}

/** The last reading of a device, short, to tell it apart in a list. */
function reading(s: Record<string, unknown> | null | undefined) {
  if (!s) return null
  return (
    [
      typeof s.position === "number" ? `${s.position} %` : null,
      typeof s.on === "boolean" ? (s.on ? t("allumé") : t("éteint")) : null,
      wattsOf(s.power),
      kwhOf(s.energy_in),
    ]
      .filter(Boolean)
      .join(" · ") || null
  )
}

/** The devices of a local module left out by hand, to bring back. */
function IgnoredCard({ sourceId }: { sourceId: number }) {
  const qc = useQueryClient()
  const view = useQuery({
    queryKey: ["twins", sourceId],
    queryFn: () => api.sourceTwins(sourceId),
    refetchInterval: 60_000,
  })
  const restore = useMutation({
    mutationFn: (reference: string) =>
      api.setSourceTwin(sourceId, { reference, choice: "auto" }),
    onSuccess: (v) => {
      qc.setQueryData(["twins", sourceId], v)
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const ignored = (view.data?.devices ?? []).filter(
    (d) => d.status === "ignored"
  )
  if (ignored.length === 0) return null
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Appareils ignorés")}</CardTitle>
        <CardDescription>
          {t(
            "Le module les voit toujours, Breezone les laisse de côté. Rétablis, ils reviennent sans leur ancien historique."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-2">
        {ignored.map((d) => (
          <div
            key={d.reference}
            className="flex flex-wrap items-center gap-3 rounded-2xl border p-3"
          >
            <div className="min-w-0 flex-1">
              <div className="truncate font-medium">{d.name}</div>
              {reading(d.state) && (
                <div className="tabular text-xs text-muted-foreground">
                  {reading(d.state)}
                </div>
              )}
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={restore.isPending}
              onClick={() => restore.mutate(d.reference)}
            >
              {restore.isPending && restore.variables === d.reference ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Undo2 />
              )}
              {t("Rétablir")}
            </Button>
          </div>
        ))}
      </CardContent>
    </Card>
  )
}

/** The name of a device in Breezone, changed where it is shown (empty: its module's name). */
function NameField({ device }: { device: DeviceView }) {
  const qc = useQueryClient()
  const [draft, setDraft] = useState<string | null>(null)
  const save = useMutation({
    mutationFn: (name: string) => api.updateDevice(device.id, { name }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Input
      value={draft ?? device.name}
      aria-label={t("Nom")}
      className="h-8 max-w-72 font-medium"
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        if (draft !== null && draft.trim() !== device.name)
          save.mutate(draft.trim())
        setDraft(null)
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur()
      }}
    />
  )
}

/**
 * What became of each device of a cloud module: the twin of a local device (it stays driven
 * locally, the cloud only does what the local cannot), a device of its own, or ignored.
 */
function TwinsCard({ sourceId }: { sourceId: number }) {
  const qc = useQueryClient()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  // Its device in Breezone (a device of its own only), to name it as one wishes.
  const deviceOf = (reference: string) =>
    devices.data?.find(
      (x) => x.source_id === sourceId && x.reference === reference
    )
  const twins = useQuery({
    queryKey: ["twins", sourceId],
    queryFn: () => api.sourceTwins(sourceId),
    refetchInterval: 60_000,
  })
  // How the last choice of each device ended, shown a moment by its side.
  const [outcome, setOutcome] = useState<Record<string, boolean>>({})
  const show = (reference: string, ok: boolean) => {
    setOutcome((o) => ({ ...o, [reference]: ok }))
    setTimeout(
      () =>
        setOutcome((o) => {
          const rest = { ...o }
          delete rest[reference]
          return rest
        }),
      2500
    )
  }
  const set = useMutation({
    mutationFn: (input: Parameters<typeof api.setSourceTwin>[1]) =>
      api.setSourceTwin(sourceId, input),
    onSuccess: (v, input) => {
      qc.setQueryData(["twins", sourceId], v)
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      show(input.reference, true)
    },
    onError: (e, input) => {
      toast.error(errorText(e))
      show(input.reference, false)
    },
  })
  const data = twins.data
  if (!data || data.devices.length === 0) return null
  const key = (sid: number, reference: string) => `${sid}:${reference}`
  const local = (sid: number, reference: string) =>
    data.locals.find((l) => l.source_id === sid && l.reference === reference)
  const linked = data.devices.filter((d) => d.status === "linked").length
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Rapprochement avec vos appareils")}</CardTitle>
        <CardDescription>
          {t(
            "Un appareil déjà présent en local n'est pas ajouté une seconde fois : reliez-le à son appareil local (il reste piloté en local, le cloud ne sert qu'à ce que le local ne sait pas faire), ou ignorez-le. {n} relié(s) sur {total}.",
            { n: linked, total: data.devices.length }
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-2">
        {data.devices.map((d) => {
          const twin = d.twin_of ? local(d.twin_of[0], d.twin_of[1]) : null
          const value =
            d.status === "ignored"
              ? "ignore"
              : d.status === "own"
                ? d.chosen
                  ? "own"
                  : "auto"
                : d.chosen && d.twin_of
                  ? key(d.twin_of[0], d.twin_of[1])
                  : "auto"
          const busy = set.isPending && set.variables?.reference === d.reference
          const asked = busy
            ? set.variables.choice === "link"
              ? key(set.variables.source_id!, set.variables.local!)
              : set.variables.choice
            : value
          const candidates = data.locals.filter(
            (l) => family(l.kind) === family(d.kind)
          )
          return (
            <div
              key={d.reference}
              className="flex flex-wrap items-center gap-3 rounded-2xl border p-3"
            >
              <div className="min-w-0 flex-1">
                {(() => {
                  const own = d.status === "own" ? deviceOf(d.reference) : null
                  if (!own)
                    return <div className="truncate font-medium">{d.name}</div>
                  return (
                    <>
                      <NameField device={own} />
                      {own.name !== d.name && (
                        <div className="truncate text-xs text-muted-foreground">
                          {t("Dans Netatmo : {name}", { name: d.name })}
                        </div>
                      )}
                    </>
                  )
                })()}
                <div className="text-xs text-muted-foreground">
                  {d.status === "linked" && twin
                    ? t("Même appareil que « {name} » ({source}){how}", {
                        name: twin.name,
                        source: twin.source,
                        how: d.chosen ? "" : t(", trouvé par son nom"),
                      })
                    : d.status === "ignored"
                      ? t("Ignoré")
                      : t("Appareil à part")}
                  {reading(d.state) && (
                    <span className="tabular"> · {reading(d.state)}</span>
                  )}
                </div>
              </div>
              <span
                role="status"
                className="inline-flex size-5 items-center justify-center"
              >
                {busy ? (
                  <Loader2
                    aria-label={t("Envoi en cours")}
                    className="size-4 animate-spin text-muted-foreground"
                  />
                ) : outcome[d.reference] === true ? (
                  <Check
                    aria-label={t("Appliqué")}
                    className="size-4 animate-in text-success duration-200 zoom-in-50 fade-in"
                  />
                ) : outcome[d.reference] === false ? (
                  <X
                    aria-label={t("Refusé")}
                    className="size-4 animate-in text-destructive duration-200 zoom-in-50 fade-in"
                  />
                ) : null}
              </span>
              <Select
                value={asked}
                disabled={busy}
                onValueChange={(v) => {
                  if (v === "auto" || v === "own" || v === "ignore")
                    set.mutate({ reference: d.reference, choice: v })
                  else {
                    const [sid, ...rest] = v.split(":")
                    set.mutate({
                      reference: d.reference,
                      choice: "link",
                      source_id: Number(sid),
                      local: rest.join(":"),
                    })
                  }
                }}
              >
                <SelectTrigger className="w-64">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="auto">
                    {t("Automatique (par le nom)")}
                  </SelectItem>
                  {candidates.map((l) => (
                    <SelectItem
                      key={key(l.source_id, l.reference)}
                      value={key(l.source_id, l.reference)}
                    >
                      {t("Même que « {name} »", { name: l.name })}
                    </SelectItem>
                  ))}
                  <SelectItem value="own">{t("Appareil à part")}</SelectItem>
                  <SelectItem value="ignore">{t("Ignorer")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          )
        })}
      </CardContent>
    </Card>
  )
}

/** Settings › Modules: the list of modules (Airzone first), and the detail of the one chosen. */
export function ModulesTab({
  airzone,
  initial,
}: {
  /** The Airzone configuration (installations, account), given by the settings page. */
  airzone: ReactNode
  /** Module shown first ("airzone" or a source id). */
  initial?: string
}) {
  const [adding, setAdding] = useState(false)
  const [params, setParams] = useSearchParams()
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const devices = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: 5000,
  })
  const rooms = useChosenRooms()
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  const manifestOf = useManifests()

  if (sources.isLoading) return <Skeleton className="h-48 rounded-3xl" />
  const all = devices.data ?? []
  const list = sources.data ?? []
  const wanted = params.get("module") ?? initial ?? "airzone"
  // The sources of a module shown together (the generic cameras) are one entry.
  const grouped = (s: SourceView) => s.driver in GROUPS
  const linked = list.find((s) => String(s.id) === wanted)
  const group =
    Object.keys(GROUPS).find((g) => wanted === groupId(g)) ??
    (linked && grouped(linked) ? linked.driver : undefined)
  const selected = group ? undefined : linked
  const browsing = wanted === "library"
  const members = group ? list.filter((s) => s.driver === group) : []
  const choose = (id: string) =>
    setParams((p) => {
      const next = new URLSearchParams(p)
      next.set("tab", "modules")
      next.set("module", id)
      next.delete("airzone")
      return next
    })
  // This module's installations: those reached through another server are that server's.
  const installations = (status.data ?? []).filter((i) => !i.node)
  const airzoneOnline =
    installations.length > 0 &&
    installations.every((i) => i.connection.state === "online")
  const item = (
    id: string,
    active: boolean,
    icon: ReactNode,
    name: string,
    dot: string | null
  ) => (
    <button
      key={id}
      type="button"
      onClick={() => choose(id)}
      aria-current={active ? "page" : undefined}
      className={cn(
        "flex shrink-0 items-center gap-2.5 rounded-xl px-3 py-2.5 text-left text-sm font-medium text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground md:w-full",
        active && "bg-muted text-foreground"
      )}
    >
      {icon}
      <span className="min-w-0 flex-1 truncate">{name}</span>
      {dot && <span className={cn("size-2 shrink-0 rounded-full", dot)} />}
    </button>
  )
  const dotOf = (s: SourceView) =>
    s.status.state === "online"
      ? "bg-success"
      : s.status.state === "offline" || s.status.state === "error"
        ? "bg-destructive"
        : "bg-muted-foreground"

  return (
    <div className="grid items-start gap-5 md:grid-cols-[220px_minmax(0,1fr)]">
      <nav
        aria-label={t("Modules")}
        className="flex gap-1 overflow-x-auto rounded-3xl border bg-card p-2 md:flex-col md:overflow-visible"
      >
        {item(
          "library",
          browsing,
          <Library className="size-4 text-primary" />,
          t("Bibliothèque"),
          null
        )}
        {item(
          "airzone",
          !selected && !group,
          <AirVent className="size-4 text-heat" />,
          "Airzone",
          installations.length
            ? airzoneOnline
              ? "bg-success"
              : "bg-warning"
            : null
        )}
        {list.map((s) => {
          const Icon = DRIVER[s.driver]?.icon ?? Zap
          if (grouped(s)) {
            const same = list.filter((x) => x.driver === s.driver)
            // Once, where the first of them is.
            if (same[0].id !== s.id) return null
            const worst =
              same.map(dotOf).find((d) => d === "bg-destructive") ??
              same.map(dotOf).find((d) => d !== "bg-success") ??
              "bg-success"
            return item(
              groupId(s.driver),
              group === s.driver,
              <Icon className="size-4 text-warning" />,
              `${GROUPS[s.driver].label} · ${same.length}`,
              worst
            )
          }
          return item(
            String(s.id),
            selected?.id === s.id,
            <Icon className="size-4 text-warning" />,
            s.name,
            dotOf(s)
          )
        })}
        <button
          type="button"
          onClick={() => setAdding(true)}
          className="flex shrink-0 items-center gap-2.5 rounded-xl px-3 py-2.5 text-sm font-medium text-primary hover:bg-primary/10 md:w-full"
        >
          <Plus className="size-4" /> {t("Ajouter un module")}
        </button>
      </nav>
      <div className="grid min-w-0 gap-5">
        {browsing ? (
          <LibraryPanel />
        ) : group && members.length > 0 ? (
          <GroupDetail
            key={group}
            driver={group}
            sources={members}
            devices={all.filter((d) =>
              members.some((m) => m.id === d.source_id)
            )}
            opened={linked && grouped(linked) ? linked.id : undefined}
            adding={params.get("add") === "1"}
            head={(remove) => {
              const Icon = DRIVER[group]?.icon ?? Zap
              return (
                <ModuleHead
                  icon={<Icon className="size-5" />}
                  tone={DRIVER[group]?.tone ?? "bg-muted text-muted-foreground"}
                  name={GROUPS[group].label}
                  sub={[
                    `${brand(group)} ${manifestOf(group)?.version ?? ""}`.trim(),
                    t("{n} {item}(s)", {
                      n: members.length,
                      item: GROUPS[group].item,
                    }),
                  ].join(" · ")}
                  actions={remove}
                />
              )
            }}
          />
        ) : selected ? (
          <SourceDetail
            key={selected.id}
            source={selected}
            devices={all.filter((d) => d.source_id === selected.id)}
            all={all}
            rooms={rooms ?? []}
            onSearch={() => setAdding(true)}
          />
        ) : (
          <AirzoneDetail>{airzone}</AirzoneDetail>
        )}
      </div>
      <AddModuleDialog open={adding} onClose={() => setAdding(false)} />
    </div>
  )
}
