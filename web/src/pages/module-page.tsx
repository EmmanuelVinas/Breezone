import { useQuery } from "@tanstack/react-query"
import { useParams } from "react-router"
import { CircleAlert } from "lucide-react"
import type { DeviceView, UiBlock } from "@/lib/api"
import { api } from "@/lib/api"
import { deviceType, DeviceTypeIcon } from "@/lib/device-icons"
import { primaryText } from "@/lib/generic-device"
import { lang, t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { GenericControls } from "@/components/generic-controls"
import { Card, CardContent } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"

/** The blocks this version draws; any other says that it needs an update. */
const KNOWN = new Set(["devices", "console"])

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

function DevicesBlock({ block }: { block: UiBlock }) {
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const kind = typeof block.kind === "string" ? block.kind : null
  const shown = (devices.data ?? []).filter(
    (d) => !kind || deviceType(d).id === kind
  )
  if (devices.isLoading) return <Skeleton className="h-48 rounded-3xl" />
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

function Block({ block }: { block: UiBlock }) {
  if (!KNOWN.has(block.block)) return <UnknownBlock />
  switch (block.block) {
    case "devices":
      return <DevicesBlock block={block} />
    case "console": {
      const parts = Array.isArray(block.parts) ? (block.parts as UiBlock[]) : []
      return (
        <div
          className={cn(
            "grid gap-4 rounded-3xl border bg-card/60 p-4 md:grid-cols-[repeat(auto-fit,minmax(240px,1fr))]",
            block.dock === "bottom" &&
              "sticky bottom-4 z-10 backdrop-blur supports-[backdrop-filter]:bg-card/80"
          )}
        >
          {parts.map((p, i) => (
            <Block key={i} block={p} />
          ))}
        </div>
      )
    }
  }
  return null
}

/** A page a module adds (`pages` of its manifest), drawn from its blocks. */
export function ModulePage() {
  const { module, page } = useParams()
  const pages = useQuery({ queryKey: ["ui-pages"], queryFn: api.uiPages })
  const found = pages.data?.find((p) => p.module === module && p.id === page)
  if (pages.isLoading) return <Skeleton className="h-64 rounded-3xl" />
  if (!found)
    return (
      <p className="text-sm text-muted-foreground">
        {t("Cette page n'existe plus : son module a été retiré ou désactivé.")}
      </p>
    )
  return (
    <>
      <PageHeader title={found.label[lang()]} />
      <div className="grid gap-6">
        {found.blocks.map((b, i) => (
          <Block key={i} block={b} />
        ))}
      </div>
    </>
  )
}
