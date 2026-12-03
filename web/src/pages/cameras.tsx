import { useQuery } from "@tanstack/react-query"
import { RefreshCw } from "lucide-react"
import type { DeviceView } from "@/lib/api"
import { api } from "@/lib/api"
import { t } from "@/lib/i18n"
import { PageHeader } from "@/components/app-shell"
import { CameraCard } from "@/components/camera-card"
import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { useGoesWithChosen } from "@/lib/selected-installation"

const isCamera = (d: DeviceView) => d.traits.includes("camera@1")

/** The cameras and doorbells: the picture of their last event, and what they saw. */
export function CamerasPage() {
  const devices = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: 5_000,
  })
  const goes = useGoesWithChosen()
  const all = (devices.data ?? [])
    .filter((d) => isCamera(d) && goes(d))
    .sort(
      (a, b) =>
        Number(b.kind === "doorbell") - Number(a.kind === "doorbell") ||
        a.name.localeCompare(b.name)
    )
  return (
    <>
      <PageHeader
        title={t("Caméras")}
        description={t(
          "L'image de chaque caméra et sonnette, et leur dernier événement ; le direct pour celles qui ont un flux."
        )}
        actions={
          <Button
            variant="outline"
            size="sm"
            onClick={() => devices.refetch()}
            disabled={devices.isFetching}
          >
            <RefreshCw className={devices.isFetching ? "animate-spin" : ""} />
            {t("Actualiser")}
          </Button>
        }
      />
      {devices.isLoading ? (
        <Skeleton className="h-64 rounded-3xl" />
      ) : all.length === 0 ? (
        <p className="text-sm text-muted-foreground">
          {t(
            "Aucune caméra : ajoutez une caméra générique ou Reolink dans Réglages › Modules, ou connectez un compte EZVIZ dans Réglages › Comptes et services."
          )}
        </p>
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {all.map((d) => (
            <CameraCard key={d.id} device={d} />
          ))}
        </div>
      )}
    </>
  )
}
