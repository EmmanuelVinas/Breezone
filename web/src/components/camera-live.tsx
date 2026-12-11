import { useEffect, useRef, useState } from "react"
import Hls from "hls.js"
import { CircleAlert, Image, Loader2, Maximize, RefreshCw } from "lucide-react"
import type { DeviceView } from "@/lib/api"
import { ApiError, openLive } from "@/lib/api"
import { appUrl } from "@/lib/base"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"

type Phase =
  | { kind: "connecting" }
  | { kind: "playing"; codec: string; width: number; height: number }
  | { kind: "failed"; message: string }
  | { kind: "codec"; codec: string }

/** Whether this browser decodes the video of the stream (H.265 is not everywhere). */
function playable(codec: string, video: HTMLVideoElement) {
  const type = `video/mp4; codecs="${codec}"`
  if (typeof MediaSource !== "undefined" && MediaSource.isTypeSupported(type))
    return true
  return video.canPlayType(type) !== ""
}

/** The video of a camera, live, through the server (HLS); the last picture behind until it plays. */
function LivePlayer({
  device,
  poster,
}: {
  device: DeviceView
  poster: string | null
}) {
  const video = useRef<HTMLVideoElement>(null)
  const [phase, setPhase] = useState<Phase>({ kind: "connecting" })
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    const el = video.current
    if (!el) return
    let hls: Hls | null = null
    let gone = false
    setPhase({ kind: "connecting" })
    openLive(device.id)
      .then((live) => {
        if (gone) return
        if (!playable(live.codec, el)) {
          setPhase({ kind: "codec", codec: live.codec })
          return
        }
        const src = appUrl(live.url)
        const fail = () =>
          setPhase({
            kind: "failed",
            message: t("La vidéo s'est interrompue."),
          })
        if (Hls.isSupported()) {
          hls = new Hls({
            liveSyncDurationCount: 2,
            maxLiveSyncPlaybackRate: 1.5,
          })
          hls.on(Hls.Events.ERROR, (_, data) => {
            if (data.fatal) fail()
          })
          hls.loadSource(src)
          hls.attachMedia(el)
        } else {
          // Safari on the iPhone plays HLS itself.
          el.src = src
          el.onerror = fail
        }
        el.onplaying = () =>
          setPhase({
            kind: "playing",
            codec: live.codec,
            width: live.width,
            height: live.height,
          })
        el.play().catch(() => {})
      })
      .catch((e) => {
        if (gone) return
        setPhase({
          kind: "failed",
          message: e instanceof ApiError ? e.message : errorText(e as Error),
        })
      })
    return () => {
      gone = true
      hls?.destroy()
      el.removeAttribute("src")
      el.load()
    }
  }, [device.id, attempt])

  const format =
    phase.kind === "playing"
      ? [
          phase.codec.startsWith("hvc") || phase.codec.startsWith("hev")
            ? "H.265"
            : "H.264",
          // A relayed camera may not say its size.
          phase.width > 0 ? `${phase.width} × ${phase.height}` : null,
        ]
          .filter(Boolean)
          .join(" · ")
      : null

  return (
    <div className="grid gap-3">
      <div className="relative aspect-video overflow-hidden rounded-2xl bg-black">
        {poster && phase.kind !== "playing" && (
          <img
            src={poster}
            alt=""
            className="absolute inset-0 size-full object-cover"
          />
        )}
        <video
          ref={video}
          muted
          playsInline
          autoPlay
          className="absolute inset-0 size-full object-contain"
          aria-label={t("Direct de « {name} »", { name: device.name })}
        />
        {phase.kind === "playing" && (
          <Badge className="absolute top-3 left-3 gap-1.5 bg-destructive font-semibold tracking-wide text-white">
            <span className="size-1.5 rounded-full bg-white" />
            {t("DIRECT")}
          </Badge>
        )}
        {phase.kind !== "playing" && (
          <div className="absolute inset-0 grid place-items-center bg-black/55 p-6 text-center text-sm text-white">
            <div className="grid max-w-sm justify-items-center gap-3">
              {phase.kind === "connecting" ? (
                <>
                  <Loader2 className="size-6 animate-spin" />
                  {t("Connexion à la caméra…")}
                </>
              ) : phase.kind === "codec" ? (
                <>
                  <CircleAlert className="size-6" />
                  {t(
                    "Ce flux est en H.265 : ce navigateur ne sait pas le lire. Réglez la caméra en H.264."
                  )}
                </>
              ) : (
                <>
                  <CircleAlert className="size-6" />
                  {phase.message}
                  <Button
                    variant="outline"
                    size="sm"
                    className="border-white/30 bg-transparent text-white hover:bg-white/10"
                    onClick={() => setAttempt((n) => n + 1)}
                  >
                    <RefreshCw /> {t("Réessayer")}
                  </Button>
                </>
              )}
            </div>
          </div>
        )}
        {format && (
          <span className="absolute right-3 bottom-3 rounded-md bg-black/50 px-2 py-1 text-xs text-white">
            {format}
          </span>
        )}
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-xs text-muted-foreground">
          {t(
            "Un seul flux par caméra, partagé par tous ceux qui regardent ; il se ferme une minute après le dernier."
          )}
        </span>
        <Button
          variant="outline"
          size="sm"
          disabled={phase.kind !== "playing"}
          onClick={() => video.current?.requestFullscreen?.().catch(() => {})}
        >
          <Maximize /> {t("Plein écran")}
        </Button>
      </div>
    </div>
  )
}

/** The live view of a camera, in a dialog; « Image fixe » goes back to the card. */
export function LiveDialog({
  device,
  poster,
  open,
  onOpenChange,
}: {
  device: DeviceView
  poster: string | null
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-4xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            {device.name}
            <Button
              variant="ghost"
              size="sm"
              className="mr-6 ml-auto"
              onClick={() => onOpenChange(false)}
            >
              <Image /> {t("Image fixe")}
            </Button>
          </DialogTitle>
          <DialogDescription className="sr-only">
            {t("Direct de « {name} »", { name: device.name })}
          </DialogDescription>
        </DialogHeader>
        {open && <LivePlayer device={device} poster={poster} />}
      </DialogContent>
    </Dialog>
  )
}
