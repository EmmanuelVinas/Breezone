import { useEffect, useMemo, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ChevronDown,
  ChevronRight,
  Download,
  ImageOff,
  Loader2,
  Plus,
  RefreshCw,
  Trash2,
} from "lucide-react"
import { toast } from "sonner"
import type { DeviceView, SourceView } from "@/lib/api"
import { api, devicePicture } from "@/lib/api"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Confirm } from "@/components/confirm"
import {
  AddWithConfig,
  ModuleSettingsCard,
  useDrivers,
} from "@/components/module-config"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"

/**
 * The modules whose sources are shown together, as one module with a list: one source per camera,
 * as Home Assistant's generic camera has one entry per camera.
 */
export const GROUPS: Record<string, { label: string; item: string }> = {
  generic_camera: { label: t("Caméras génériques"), item: t("caméra") },
}

export const groupId = (driver: string) => `group:${driver}`

const invalidate = (qc: ReturnType<typeof useQueryClient>) => {
  qc.invalidateQueries({ queryKey: ["sources"] })
  qc.invalidateQueries({ queryKey: ["ui-pages"] })
  qc.invalidateQueries({ queryKey: ["devices"] })
}

/** A small picture of the camera, read again when it has a newer one. */
function Thumb({ device }: { device: DeviceView | undefined }) {
  const imageAt =
    typeof device?.state?.image_at === "number" ? device.state.image_at : null
  const picture = useQuery({
    queryKey: ["picture", device?.id, imageAt],
    queryFn: () => devicePicture(device!.id),
    enabled: !!device && imageAt !== null,
    staleTime: Infinity,
    retry: false,
  })
  const url = useMemo(
    () => (picture.data ? URL.createObjectURL(picture.data) : null),
    [picture.data]
  )
  useEffect(() => () => void (url && URL.revokeObjectURL(url)), [url])
  return (
    <div className="grid aspect-video w-24 shrink-0 place-items-center overflow-hidden rounded-lg bg-muted text-muted-foreground">
      {url ? (
        <img src={url} alt="" className="size-full object-cover" />
      ) : (
        <ImageOff className="size-4" />
      )}
    </div>
  )
}

function CameraRow({
  source,
  device,
  open,
  onToggle,
}: {
  source: SourceView
  device: DeviceView | undefined
  open: boolean
  onToggle: () => void
}) {
  const qc = useQueryClient()
  const online = source.status.state === "online"
  const config = source.config
  const refresh = useMutation({
    mutationFn: () => api.refreshSource(source.id),
    onSuccess: (s) => {
      invalidate(qc)
      if (s.status.state === "online")
        toast.success(t("« {name} » répond", { name: s.name }))
      else toast.error(s.status.last_error ?? t("Injoignable"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const remove = useMutation({
    mutationFn: () => api.deleteSource(source.id),
    onSuccess: () => {
      toast.success(t("« {name} » retiré", { name: source.name }))
      invalidate(qc)
    },
    onError: (e) => toast.error(errorText(e)),
  })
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
  return (
    <div className="overflow-hidden rounded-2xl border bg-muted/30">
      <div className="flex items-center gap-3 p-3">
        <button
          type="button"
          onClick={onToggle}
          aria-expanded={open}
          className="flex min-w-0 flex-1 items-center gap-3 text-left"
        >
          <Thumb device={device} />
          <div className="grid min-w-0 gap-1.5">
            <div className="flex flex-wrap items-center gap-2">
              <b className="truncate">{source.name}</b>
              <Badge variant="outline" className="gap-1.5">
                <span
                  className={cn(
                    "size-2 rounded-full",
                    online ? "bg-success" : "bg-muted-foreground"
                  )}
                />
                {online ? t("En ligne") : t("Hors ligne")}
              </Badge>
            </div>
            <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
              {typeof config.stream_url === "string" && config.stream_url && (
                <Badge variant="secondary">{t("Flux")}</Badge>
              )}
              {typeof config.image_url === "string" && config.image_url && (
                <Badge variant="secondary">{t("Image")}</Badge>
              )}
              {!online && source.status.last_error && (
                <span className="truncate text-destructive">
                  {source.status.last_error}
                </span>
              )}
            </div>
          </div>
        </button>
        <Button
          variant="outline"
          size="sm"
          onClick={() => refresh.mutate()}
          disabled={refresh.isPending}
        >
          <RefreshCw className={refresh.isPending ? "animate-spin" : ""} />
          {t("Tester")}
        </Button>
        <button
          type="button"
          onClick={onToggle}
          aria-label={open ? t("Replier") : t("Déplier")}
          className="text-muted-foreground"
        >
          {open ? (
            <ChevronDown className="size-5" />
          ) : (
            <ChevronRight className="size-5" />
          )}
        </button>
      </div>
      {open && (
        <div className="grid gap-3 border-t p-3">
          <ModuleSettingsCard key={source.id} source={source} />
          <div className="flex flex-wrap justify-between gap-2">
            <Button
              variant="ghost"
              onClick={() => diagnostic.mutate()}
              disabled={diagnostic.isPending}
            >
              {diagnostic.isPending ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Download />
              )}
              {t("Diagnostic")}
            </Button>
            <Confirm
              title={t("Retirer « {name} » ?", { name: source.name })}
              description={t(
                "Ses appareils disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié."
              )}
              onConfirm={() => remove.mutate()}
            >
              <Button variant="outline" className="text-destructive">
                <Trash2 /> {t("Retirer cette caméra")}
              </Button>
            </Confirm>
          </div>
        </div>
      )}
    </div>
  )
}

/** A module whose sources go together (the generic cameras): one card listing them, and adding one. */
export function GroupDetail({
  driver,
  sources,
  devices,
  head,
  opened,
  adding: addingFirst,
}: {
  driver: string
  sources: SourceView[]
  devices: DeviceView[]
  /** The head of the page (icon, name, version), with its « Retirer » given here. */
  head: (remove: React.ReactNode) => React.ReactNode
  /** The source to show unfolded (from a link to it). */
  opened?: number
  /** Opens the form of a new one at once (« Ajouter un module » when the module exists). */
  adding?: boolean
}) {
  const qc = useQueryClient()
  const drivers = useDrivers()
  const info = drivers.data?.find((d) => d.id === driver)
  const group = GROUPS[driver]
  const [open, setOpen] = useState<number | null>(opened ?? null)
  const [adding, setAdding] = useState(!!addingFirst)
  const removeAll = useMutation({
    mutationFn: async () => {
      for (const s of sources) await api.deleteSource(s.id)
    },
    onSuccess: () => {
      toast.success(t("« {name} » retiré", { name: group.label }))
      invalidate(qc)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const remove = (
    <Confirm
      title={t("Retirer « {name} » ?", { name: group.label })}
      description={t(
        "Ses {n} {item}(s) disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié.",
        { n: sources.length, item: group.item }
      )}
      onConfirm={() => removeAll.mutate()}
    >
      <Button variant="outline" className="text-destructive">
        <Trash2 /> {t("Retirer")}
      </Button>
    </Confirm>
  )
  return (
    <>
      {head(remove)}
      <Card className="rounded-3xl">
        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
          <div className="grid gap-1.5">
            <CardTitle>{t("Caméras")}</CardTitle>
            <CardDescription>
              {t(
                "Une caméra par ligne : son flux pour le direct, son image fixe pour les cartes. Chacune garde son identifiant et son mot de passe (chiffré)."
              )}
            </CardDescription>
          </div>
          <Button onClick={() => setAdding(true)} disabled={adding}>
            <Plus /> {t("Ajouter une caméra")}
          </Button>
        </CardHeader>
        <CardContent className="grid gap-3">
          {adding && info && (
            <AddWithConfig
              info={info}
              name={t("Caméra")}
              onCancel={() => setAdding(false)}
              onDone={(s) => {
                setAdding(false)
                setOpen(s.id)
                invalidate(qc)
                toast.success(t("« {name} » ajouté", { name: s.name }))
              }}
            />
          )}
          {sources.map((s) => (
            <CameraRow
              key={s.id}
              source={s}
              device={devices.find((d) => d.source_id === s.id)}
              open={open === s.id}
              onToggle={() => setOpen(open === s.id ? null : s.id)}
            />
          ))}
        </CardContent>
      </Card>
    </>
  )
}
