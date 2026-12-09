import { useEffect, useRef, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2 } from "lucide-react"
import { toast } from "sonner"
import { api, type SourceView } from "@/lib/api"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"

/** Turns Zigbee on in the radio container: pick the coordinator, wait for it to start, add the module. */
export function ZigbeeSetupCard({
  onDone,
}: {
  onDone: (s: SourceView) => void
}) {
  const qc = useQueryClient()
  const setup = useQuery({
    queryKey: ["zigbee-setup"],
    queryFn: api.zigbeeSetup,
    refetchOnWindowFocus: false,
  })
  const [picked, setPicked] = useState<string>()
  const [typed, setTyped] = useState("")
  const start = useMutation({
    mutationFn: (coordinator: string) => api.startZigbee(coordinator),
    onSuccess: (s) => qc.setQueryData(["zigbee-setup"], s),
    onError: (e) => toast.error(errorText(e)),
  })
  const token = setup.data?.token
  const host = setup.data?.host
  // Requested: the module is added as soon as the container answers.
  const add = useMutation({
    mutationFn: () =>
      api.createSource({
        driver: "zigbee2mqtt",
        name: "Zigbee",
        config: { host: host!, token: token! },
      }),
    onSuccess: onDone,
  })
  const adding = useRef(add.mutate)
  useEffect(() => {
    adding.current = add.mutate
  })
  const [tries, setTries] = useState(0)
  useEffect(() => {
    if (!token || !host || tries >= 30) return
    const timer = setTimeout(() => {
      adding.current()
      setTries((n) => n + 1)
    }, 4000)
    return () => clearTimeout(timer)
  }, [token, host, tries])

  const data = setup.data
  // No container, or one set up by hand: the module is added by its address, below.
  if (!data?.available || (data.configured && !data.token)) return null
  const coordinator =
    picked === "" || data.coordinators.length === 0
      ? typed.trim()
      : (picked ?? data.coordinators[0].address)

  return (
    <div className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-3">
      <div className="text-sm font-medium">{t("Activer le Zigbee")}</div>
      {data.token ? (
        <div className="grid gap-2 text-sm text-muted-foreground">
          {tries < 30 ? (
            <p className="flex items-center gap-2">
              <Loader2 className="size-4 animate-spin" />
              {t("Démarrage du Zigbee… cela peut prendre une minute.")}
            </p>
          ) : (
            <>
              <p>
                {t(
                  "Le coordinateur ne répond pas. Vérifiez son adresse et qu'aucun autre logiciel ne l'utilise."
                )}
                {add.error && (
                  <span className="block">{errorText(add.error)}</span>
                )}
              </p>
              <Button variant="outline" onClick={() => setTries(0)}>
                {t("Réessayer")}
              </Button>
            </>
          )}
        </div>
      ) : (
        <form
          className="grid gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            start.mutate(coordinator)
          }}
        >
          <p className="text-sm text-muted-foreground">
            {t("Coordinateur (la radio Zigbee)")}
          </p>
          {data.coordinators.map((c) => (
            <button
              type="button"
              key={c.address}
              aria-pressed={coordinator === c.address}
              onClick={() => setPicked(c.address)}
              className={cn(
                "rounded-2xl border p-3 text-left",
                coordinator === c.address && "border-primary bg-primary/10"
              )}
            >
              <b className="block text-sm">{c.name}</b>
              <span className="text-xs text-muted-foreground">{c.address}</span>
            </button>
          ))}
          <Input
            value={typed}
            aria-label={t("Adresse du coordinateur")}
            placeholder={t("Adresse du coordinateur")}
            onFocus={() => setPicked("")}
            onChange={(e) => setTyped(e.target.value)}
          />
          <Button type="submit" disabled={!coordinator || start.isPending}>
            {t("Activer le Zigbee")}
          </Button>
        </form>
      )}
    </div>
  )
}
