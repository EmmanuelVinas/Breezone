import { useEffect, useRef, useState } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import { Monitor, Zap } from "lucide-react"
import { toast } from "sonner"
import type { DeviceView } from "@/lib/api"
import { api } from "@/lib/api"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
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
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"

/** How long the bridge is asked for its key of the stream, once its button is to be pressed. */
const LINK_S = 90

type State = Record<string, unknown>
const stateOf = (d: DeviceView): State => (d.state ?? {}) as State
const words = (v: unknown): string[] =>
  Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []

export const isArea = (d: DeviceView) => d.traits.includes("light.show@1")

/**
 * The real time of a source's entertainment areas (`light.show@1`): link the bridge once (its
 * button pressed), then the areas, and the deck of the « Ambience » page that streams to each.
 */
export function RealtimeCard({ devices }: { devices: DeviceView[] }) {
  const areas = devices.filter(isArea)
  const all = useQuery({ queryKey: ["devices"], queryFn: api.devices }).data
  const [linking, setLinking] = useState(false)
  if (!areas.length) return null
  const linked = areas.some((a) => stateOf(a).linked === true)
  // The deck that streams to an area: the one whose lights name it.
  const deckOf = (a: DeviceView) =>
    (all ?? []).find(
      (x) =>
        x.traits.some((tr) => tr.startsWith("audio.deck@")) &&
        words(stateOf(x).deck_lights).includes(a.name)
    )
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div>
          <CardTitle className="flex items-center gap-2">
            <Zap className="size-4 text-warning" /> {t("Temps réel")}
          </CardTitle>
          <CardDescription>
            {linked
              ? t("Zones de divertissement du pont (créées dans l'app Hue) :")
              : t(
                  "Le temps réel (effet « Au rythme » de la page Ambiance) passe par le flux de divertissement : 25 changements par seconde. Il demande une clé que le pont ne donne qu'avec un appui sur son bouton."
                )}
          </CardDescription>
        </div>
        {linked ? (
          <span className="inline-flex items-center gap-1.5 text-[11px] font-extrabold tracking-wider text-warning">
            <i className="size-1.5 rounded-full bg-warning" />
            {t("RELIÉ")}
          </span>
        ) : (
          <span className="text-sm text-muted-foreground">
            {t("pas relié")}
          </span>
        )}
      </CardHeader>
      <CardContent className="grid gap-3">
        {linked ? (
          <>
            {areas.map((a) => {
              const deck = deckOf(a)
              return (
                <div
                  key={a.id}
                  className="flex items-center gap-3 rounded-2xl border px-3 py-2.5"
                >
                  <Monitor className="size-4 shrink-0 text-muted-foreground" />
                  <div className="min-w-0 flex-1">
                    <div className="font-semibold">{a.name}</div>
                    <div className="truncate text-sm text-muted-foreground">
                      {words(stateOf(a).lights).join(", ")}
                    </div>
                  </div>
                  {deck ? (
                    <span className="rounded-md bg-warning px-1.5 py-0.5 text-[10px] font-extrabold text-primary-foreground">
                      {deck.reference === "deck_b"
                        ? t("PLATINE B")
                        : t("PLATINE A")}
                    </span>
                  ) : (
                    <span className="text-sm text-muted-foreground">
                      {t("libre")}
                    </span>
                  )}
                </div>
              )
            })}
            <p className="text-sm text-muted-foreground">
              {t(
                "Pendant le flux, les lampes d'une zone ne répondent plus aux autres ordres : elles reprennent quand la platine s'arrête."
              )}
            </p>
          </>
        ) : (
          <div className="flex justify-end">
            <Button onClick={() => setLinking(true)}>
              <Zap /> {t("Relier pour le temps réel")}
            </Button>
          </div>
        )}
      </CardContent>
      {linking && (
        <LinkDialog area={areas[0]} onClose={() => setLinking(false)} />
      )}
    </Card>
  )
}

/** Asks the bridge for its key every two seconds while its button is to be pressed. */
function LinkDialog({
  area,
  onClose,
}: {
  area: DeviceView
  onClose: () => void
}) {
  const qc = useQueryClient()
  const [left, setLeft] = useState(LINK_S)
  const asking = useRef(false)
  // The countdown runs once, whatever the page draws again meanwhile.
  const close = useRef(onClose)
  useEffect(() => {
    close.current = onClose
  })
  useEffect(() => {
    const onClose = () => close.current()
    const started = Date.now()
    const timer = window.setInterval(() => {
      const rest = LINK_S - Math.floor((Date.now() - started) / 1000)
      setLeft(Math.max(0, rest))
      if (rest <= 0) {
        window.clearInterval(timer)
        toast.error(t("Le bouton du pont n'a pas été pressé à temps."))
        onClose()
        return
      }
      if (asking.current || (LINK_S - rest) % 2 !== 0) return
      asking.current = true
      api
        .act(area.id, "light.show", "link", {})
        .then(() => {
          window.clearInterval(timer)
          toast.success(t("Pont relié pour le temps réel"))
          qc.invalidateQueries({ queryKey: ["devices"] })
          onClose()
        })
        .catch((e) => {
          // Not pressed yet: asked again two seconds later.
          if (!/button|bouton/i.test(errorText(e))) {
            window.clearInterval(timer)
            toast.error(errorText(e))
            onClose()
          }
        })
        .finally(() => {
          asking.current = false
        })
    }, 1000)
    return () => window.clearInterval(timer)
  }, [area.id, qc])
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Zap className="size-4 text-warning" />
            {t("Relier le pont pour le temps réel")}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Appuyez sur le gros bouton rond du pont Hue. Breezone attend {n} secondes.",
              { n: LINK_S }
            )}
          </DialogDescription>
        </DialogHeader>
        <div
          className="mx-auto my-2 grid size-20 place-items-center rounded-full border-[6px] border-muted border-t-primary text-lg font-extrabold tabular-nums"
          aria-live="polite"
        >
          {left}
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("Annuler")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
