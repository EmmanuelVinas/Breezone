import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { api, type MqttBroker, type SourceView } from "@/lib/api"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"

/** The MQTT module on Breezone's broker, added once: the new source, or none when it was there. */
async function brokerSource(b: MqttBroker): Promise<SourceView | null> {
  if (!b.on || !b.password) return null
  const sources = await api.sources()
  if (
    sources.some((s) => s.driver === "mqtt" && s.config.host === b.local_host)
  )
    return null
  return api.createSource({
    driver: "mqtt",
    name: "MQTT (Breezone)",
    config: { host: b.local_host, user: b.user, password: b.password },
  })
}

/** Breezone's own MQTT broker, for a home without one: turned on, the MQTT module is added to it. */
export function MqttBrokerCard({
  onDone,
}: {
  onDone: (s: SourceView) => void
}) {
  const qc = useQueryClient()
  const broker = useQuery({
    queryKey: ["mqtt-broker"],
    queryFn: api.mqttBroker,
    refetchOnWindowFocus: false,
  })
  const toggle = useMutation({
    mutationFn: (on: boolean) => api.setMqttBroker(on),
    onSuccess: async (b) => {
      qc.setQueryData(["mqtt-broker"], b)
      const source = await brokerSource(b)
      if (source) onDone(source)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const b = broker.data
  if (!b?.available) return null
  const host = `${window.location.hostname}:${b.port}`

  return (
    <div className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-3">
      <div className="text-sm font-medium">{t("Broker MQTT de Breezone")}</div>
      {b.on ? (
        <div className="grid gap-2 text-sm">
          <p className="text-muted-foreground">
            {t(
              "Donnez à vos appareils cette adresse, cet utilisateur et ce mot de passe :"
            )}
          </p>
          <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
            <dt className="text-muted-foreground">{t("Adresse")}</dt>
            <dd className="font-mono break-all">{host}</dd>
            <dt className="text-muted-foreground">{t("Utilisateur")}</dt>
            <dd className="font-mono">{b.user}</dd>
            <dt className="text-muted-foreground">{t("Mot de passe")}</dt>
            <dd className="font-mono break-all">{b.password}</dd>
          </dl>
          {!b.running && (
            <p className="text-destructive">
              {t("Le broker ne tourne pas : le port est peut-être déjà pris.")}
            </p>
          )}
          <Button
            variant="outline"
            disabled={toggle.isPending}
            onClick={() => toggle.mutate(false)}
          >
            {t("Arrêter le broker")}
          </Button>
        </div>
      ) : (
        <div className="grid gap-2 text-sm">
          <p className="text-muted-foreground">
            {t(
              "Pas de broker MQTT chez vous ? Breezone peut en faire tourner un, protégé par un mot de passe."
            )}
          </p>
          <Button
            disabled={toggle.isPending}
            onClick={() => toggle.mutate(true)}
          >
            {t("Activer le broker de Breezone")}
          </Button>
        </div>
      )}
    </div>
  )
}

/** Turns Z-Wave on: zwave-bridge in the radio container, on Breezone's broker, with its controller. */
export function ZWaveSetupCard({
  onDone,
}: {
  onDone: (s: SourceView) => void
}) {
  const qc = useQueryClient()
  const [serial, setSerial] = useState("")
  const setup = useQuery({
    queryKey: ["zwave-setup"],
    queryFn: api.zwaveSetup,
    refetchInterval: (q) => (q.state.data?.requested ? 3000 : false),
  })
  const start = useMutation({
    mutationFn: () => api.startZWave(serial.trim()),
    onSuccess: async (s) => {
      qc.setQueryData(["zwave-setup"], s)
      const b = await api.mqttBroker()
      qc.setQueryData(["mqtt-broker"], b)
      const source = await brokerSource(b)
      if (source) onDone(source)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const s = setup.data
  if (!s?.available) return null
  return (
    <div className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-3 text-sm">
      <div className="font-medium">{t("Z-Wave (alpha)")}</div>
      {s.configured ? (
        <p className="text-muted-foreground">
          {t(
            "Z-Wave est actif. Ajoutez vos appareils depuis la passerelle Z-Wave du module MQTT (onglet Réseau)."
          )}
        </p>
      ) : s.requested ? (
        <p className="text-muted-foreground">
          {t("Démarrage du contrôleur Z-Wave…")}
        </p>
      ) : (
        <form
          className="grid gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            start.mutate()
          }}
        >
          <p className="text-muted-foreground">
            {t(
              "Breezone pilote une clé ou un contrôleur Z-Wave par son broker MQTT. Donnez son adresse sur le réseau (tcp://adresse:port) ou, pour une clé USB confiée au conteneur radio, son chemin (/dev/…)."
            )}
          </p>
          <Input
            value={serial}
            onChange={(e) => setSerial(e.target.value)}
            aria-label={t("Contrôleur Z-Wave")}
            placeholder="tcp://192.168.1.50:6638"
          />
          <Button type="submit" disabled={!serial.trim() || start.isPending}>
            {t("Activer Z-Wave")}
          </Button>
        </form>
      )}
    </div>
  )
}
