import { useState } from "react"
import { BellRing, Cctv, ImageOff, Play } from "lucide-react"
import type { DeviceView } from "@/lib/api"
import { ApiError } from "@/lib/api"
import { relativeTime } from "@/lib/format"
import { cameraEvent } from "@/lib/sensors"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { LiveDialog } from "@/components/camera-live"
import { FadingPicture, useCameraPicture } from "@/components/camera-picture"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"

const num = (v: unknown) => (typeof v === "number" ? v : null)

/** A camera or doorbell: its last picture, the live view when it has one, its last event. */
export function CameraCard({ device }: { device: DeviceView }) {
  const s = device.state ?? {}
  const { url, picture, imageAt } = useCameraPicture(device)
  const [live, setLive] = useState(false)
  const doorbell = device.kind === "doorbell"
  const online = s.online === true
  const lastAt = num(s.last_event_at)
  const rang = num(s.last_at)
  const missing =
    picture.error instanceof ApiError && picture.error.status === 409
      ? picture.error.message
      : picture.error
        ? t("L'image n'a pas pu être lue.")
        : imageAt === null
          ? s.live === true
            ? t("Pas d'image fixe : ouvrez le direct.")
            : t("Pas encore d'image aujourd'hui.")
          : null
  return (
    <Card className="h-full overflow-hidden rounded-3xl py-0">
      <div className="relative aspect-video bg-muted">
        {url ? (
          <FadingPicture
            src={url}
            alt={t("Dernière image de « {name} »", { name: device.name })}
            className="size-full"
          />
        ) : picture.isLoading ? (
          <Skeleton className="size-full rounded-none" />
        ) : (
          <div className="grid size-full place-items-center p-6 text-center text-sm text-muted-foreground">
            <div className="grid justify-items-center gap-2">
              <ImageOff className="size-6" />
              {missing}
            </div>
          </div>
        )}
        {s.motion === true && (
          <Badge className="absolute top-3 left-3 bg-warning text-white">
            {t("Mouvement")}
          </Badge>
        )}
        {s.live === true && (
          <Button
            size="sm"
            className="absolute right-3 bottom-3 rounded-full shadow-lg"
            onClick={() => setLive(true)}
          >
            <Play /> {t("Direct")}
          </Button>
        )}
      </div>
      {s.live === true && (
        <LiveDialog
          device={device}
          poster={url}
          open={live}
          onOpenChange={setLive}
        />
      )}
      <CardContent className="grid gap-2 pb-5">
        <div className="flex items-center gap-2">
          {doorbell ? (
            <BellRing className="size-4 text-primary" />
          ) : (
            <Cctv className="size-4 text-primary" />
          )}
          <h3 className="min-w-0 flex-1 truncate font-heading text-lg font-semibold">
            {device.name}
          </h3>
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
        <div className="text-sm text-muted-foreground">
          {typeof s.last_event === "string" && lastAt
            ? t("{event}, {when}", {
                event: cameraEvent(s.last_event),
                when: relativeTime(lastAt),
              })
            : t("Aucun événement aujourd'hui")}
        </div>
        {doorbell && (
          <div className="text-sm text-muted-foreground">
            {rang
              ? t("Dernier coup de sonnette {when}", {
                  when: relativeTime(rang),
                })
              : t("Pas de coup de sonnette depuis le démarrage du serveur")}
          </div>
        )}
      </CardContent>
    </Card>
  )
}
