import { createContext, useContext, useState } from "react"
import { useGoesWithChosen } from "@/lib/selected-installation"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { useParams } from "react-router"
import { CircleAlert } from "lucide-react"
import { toast } from "sonner"
import type { DeviceView, UiBlock } from "@/lib/api"
import { api } from "@/lib/api"
import { deviceType, DeviceTypeIcon } from "@/lib/device-icons"
import { errorText } from "@/lib/format"
import { primaryText } from "@/lib/generic-device"
import { lang, t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { GenericControls } from "@/components/generic-controls"
import {
  AmbianceConsole,
  LightSpots,
  MusicLibrary,
  SpeakerStage,
} from "@/components/ambiance"
import { FlowBlock, ItemsBlock } from "@/components/module-blocks"
import { Card, CardContent } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"

/** The blocks this version draws; any other says that it needs an update. */
const KNOWN = new Set([
  "devices",
  "console",
  "deck",
  "mixer",
  "pads",
  "library",
  "items",
  "flow",
])

/** The deck the library loads on, chosen by the MUSIQUE button of a deck. */
const LibraryFocus = createContext<[0 | 1 | null, (d: 0 | 1 | null) => void]>([
  null,
  () => {},
])

/** A speaker drawn flat, lit while it plays. */
function SpeakerPicture({ lit }: { lit: boolean }) {
  const dots = []
  for (let i = 0; i < 5; i++)
    for (let j = 0; j < 8; j++)
      dots.push(
        <circle key={`${i}-${j}`} cx={16 + i * 7} cy={26 + j * 7} r={1.3} />
      )
  return (
    <svg
      width="62"
      height="100"
      viewBox="0 0 62 100"
      aria-hidden="true"
      className={cn(lit ? "text-primary" : "text-muted-foreground/40")}
    >
      <rect
        x="4"
        y="4"
        width="54"
        height="92"
        rx="16"
        className="fill-background stroke-border"
      />
      <g fill="currentColor">{dots}</g>
      <circle cx="31" cy="15" r="2" fill="currentColor" />
    </svg>
  )
}

/** A device of the page as a card: its picture (speakers) or its icon, its state, its controls. */
function VisualCard({ d }: { d: DeviceView }) {
  const catalog = useQuery({
    queryKey: ["traits"],
    queryFn: api.traits,
    staleTime: Infinity,
  })
  const type = deviceType(d)
  const s = (d.state ?? {}) as Record<string, unknown>
  const playing = s.playing === true
  return (
    <Card className={cn("rounded-3xl", playing && "ring-1 ring-primary/50")}>
      <CardContent className="grid gap-3">
        <div className="grid h-28 place-items-center rounded-2xl bg-muted/50">
          {type.id === "speaker" ? (
            <SpeakerPicture lit={playing} />
          ) : (
            <DeviceTypeIcon
              of={type}
              className="size-10 text-muted-foreground"
            />
          )}
        </div>
        <div className="min-w-0">
          <div className="truncate font-medium">{d.name}</div>
          <div className="truncate text-sm text-muted-foreground">
            {d.available
              ? (primaryText(d, catalog.data) ??
                (playing ? t("en lecture") : t("en pause")))
              : t("Indisponible")}
          </div>
        </div>
        {d.available && <GenericControls d={d} />}
      </CardContent>
    </Card>
  )
}

/** The source of the devices another server shares with this one. */
const RECEIVED = "breezone.node"

function DevicesBlock({ module, block }: { module: string; block: UiBlock }) {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const goes = useGoesWithChosen()
  const kind = typeof block.kind === "string" ? block.kind : null
  // Those of the installation chosen only (see [goesWith]).
  const shown = (devices.data ?? []).filter(
    (d) => goes(d) && (!kind || deviceType(d).id === kind)
  )
  if (devices.isLoading) return <Skeleton className="h-48 rounded-3xl" />
  // The lights as spots on the sides of the page, the speakers on a stage: those of this home only,
  // not those another server shares (they light and play somewhere else).
  const here = shown.filter((d) => d.source !== RECEIVED)
  if (block.style === "spots") return <LightSpots lights={here} />
  if (block.style === "stage")
    return <SpeakerStage speakers={here} module={module} />
  if (!shown.length)
    return (
      <p className="text-sm text-muted-foreground">{t("Aucun appareil.")}</p>
    )
  return (
    <div
      className={cn(
        "grid gap-4",
        block.style === "visual"
          ? "sm:grid-cols-2 lg:grid-cols-4"
          : "sm:grid-cols-2"
      )}
    >
      {shown.map((d) => (
        <VisualCard key={d.id} d={d} />
      ))}
    </div>
  )
}

/** A block of a newer Breezone, or one this version does not draw yet. */
function UnknownBlock() {
  return (
    <Card className="rounded-3xl border-dashed">
      <CardContent className="flex items-center gap-3 text-sm text-muted-foreground">
        <CircleAlert className="size-4 shrink-0" />
        {t(
          "Cette partie de la page demande une version plus récente de Breezone."
        )}
      </CardContent>
    </Card>
  )
}

/** A device of the page's module, by its reference in its source (`deck_a`). */
function useModuleDevice(module: string, reference: unknown) {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  return devices.data?.find(
    (d) => d.source === module && d.reference === reference
  )
}

/** Its pads: buttons the automations listen to, with the names and colours given them. */
function Pads({ module, reference }: { module: string; reference: unknown }) {
  const qc = useQueryClient()
  const d = useModuleDevice(module, reference)
  const press = useMutation({
    mutationFn: (button: number) =>
      api.act(d!.id, "button", "press", { button, press: "single" }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  if (!d) return null
  const s = (d.state ?? {}) as Record<string, unknown>
  const count = Math.max(1, Number(s.buttons) || 1)
  const words = (k: string) => (Array.isArray(s[k]) ? (s[k] as string[]) : [])
  const labels = words("labels")
  const colors = words("colors")
  return (
    <div className="grid grid-cols-4 gap-2">
      {Array.from({ length: count }, (_, i) => {
        const color = /^#[0-9a-f]{6}$/i.test(colors[i] ?? "") ? colors[i] : null
        return (
          <button
            key={i}
            type="button"
            disabled={!d.can_control || !d.available}
            onClick={() => press.mutate(i + 1)}
            className={cn(
              "h-14 truncate rounded-2xl px-2 text-left text-xs font-semibold transition active:scale-95 disabled:opacity-50",
              color
                ? "text-black/80"
                : "border border-dashed bg-muted text-muted-foreground"
            )}
            style={color ? { background: color } : undefined}
          >
            {labels[i] || t("Pad {n}", { n: i + 1 })}
          </button>
        )
      })}
    </div>
  )
}

/** A device of the module (a deck, the table) with its controls, and its pads under it. */
function ModuleDeviceBlock({
  module,
  block,
}: {
  module: string
  block: UiBlock
}) {
  const d = useModuleDevice(module, block.reference)
  if (!d) return null
  return (
    <Card className="rounded-3xl">
      <CardContent className="grid gap-3">
        <div className="font-medium">{d.name}</div>
        {d.available ? (
          <GenericControls d={d} />
        ) : (
          <div className="text-sm text-muted-foreground">
            {t("Indisponible")}
          </div>
        )}
        {block.pads !== undefined && (
          <Pads module={module} reference={block.pads} />
        )}
      </CardContent>
    </Card>
  )
}

/** The devices of the module, those of the installation chosen. */
function useModuleDevices(module: string) {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const goes = useGoesWithChosen()
  return (devices.data ?? []).filter((d) => d.source === module && goes(d))
}

function TraitBlock({ module, block }: { module: string; block: UiBlock }) {
  const devices = useModuleDevices(module)
  return block.block === "items" ? (
    <ItemsBlock devices={devices} block={block} />
  ) : (
    <FlowBlock devices={devices} block={block} />
  )
}

function Block({ module, block }: { module: string; block: UiBlock }) {
  if (!KNOWN.has(block.block)) return <UnknownBlock />
  switch (block.block) {
    case "items":
    case "flow":
      return <TraitBlock module={module} block={block} />
    case "devices":
      return <DevicesBlock module={module} block={block} />
    case "library":
      return <Library module={module} block={block} />
    case "deck":
    case "mixer":
      return <ModuleDeviceBlock module={module} block={block} />
    case "pads":
      return <Pads module={module} reference={block.reference} />
    case "console": {
      const parts = Array.isArray(block.parts) ? (block.parts as UiBlock[]) : []
      if (parts.some((p) => p.block === "deck"))
        return <Console module={module} parts={parts} />
      return (
        <div className="grid items-start gap-4 rounded-3xl border bg-card/60 p-4 md:grid-cols-[repeat(auto-fit,minmax(260px,1fr))]">
          {parts.map((p, i) => (
            <Block key={i} module={module} block={p} />
          ))}
        </div>
      )
    }
  }
  return null
}

function Console({ module, parts }: { module: string; parts: UiBlock[] }) {
  const [, setFocus] = useContext(LibraryFocus)
  return (
    <AmbianceConsole
      module={module}
      parts={parts}
      onLibrary={(deck) => {
        setFocus(deck)
        document
          .getElementById("ambiance-library")
          ?.scrollIntoView({ behavior: "smooth", block: "start" })
      }}
    />
  )
}

function Library({ module, block }: { module: string; block: UiBlock }) {
  const [focus] = useContext(LibraryFocus)
  const decks = Array.isArray(block.decks)
    ? block.decks.filter((d): d is string => typeof d === "string")
    : []
  return <MusicLibrary module={module} decks={decks} focus={focus} />
}

/** A page a module adds (`pages` of its manifest), drawn from its blocks. */
export function ModulePage() {
  const { module, page } = useParams()
  const pages = useQuery({ queryKey: ["ui-pages"], queryFn: api.uiPages })
  const found = pages.data?.find((p) => p.module === module && p.id === page)
  const focus = useState<0 | 1 | null>(null)
  if (pages.isLoading) return <Skeleton className="h-64 rounded-3xl" />
  if (!found)
    return (
      <p className="text-sm text-muted-foreground">
        {t("Cette page n'existe plus : son module a été retiré ou désactivé.")}
      </p>
    )
  return (
    <LibraryFocus.Provider value={focus}>
      {/* Spots on its sides: room for them on a wide screen. */}
      <div
        className={cn(
          "relative",
          found.blocks.some((b) => b.style === "spots") && "xl:px-24"
        )}
      >
        {/* A mixing console speaks for itself: no title above it. */}
        {!found.blocks.some((b) => b.block === "console") && (
          <PageHeader title={found.label[lang()]} />
        )}
        <div className="grid gap-6">
          {found.blocks.map((b, i) => (
            <Block key={i} module={found.module} block={b} />
          ))}
        </div>
      </div>
    </LibraryFocus.Provider>
  )
}
