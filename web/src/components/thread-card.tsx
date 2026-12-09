import { useQuery } from "@tanstack/react-query"
import { ExternalLink, RefreshCw } from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import { t } from "@/lib/i18n"
import type { MeshNode } from "@/lib/network"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"

const GUIDE = "https://github.com/EmmanuelVinas/Breezone#matter-alpha"

/** A network of devices on IP (Wi-Fi, Ethernet, Thread), where Thread devices can be: not a Zigbee nor a Z-Wave one. */
export function holdsThread(gateway: DeviceView) {
  const nodes = gateway.state?.nodes
  return (
    Array.isArray(nodes) &&
    !nodes.some(
      (n) =>
        typeof n === "object" &&
        n !== null &&
        ["zigbee", "zwave"].includes(String((n as MeshNode).network))
    )
  )
}

function left(seconds: number | null) {
  if (seconds === null) return t("Sans fin")
  if (seconds < 60) return t("Valable encore {n} s", { n: seconds })
  return t("Valable encore {n} min", { n: Math.round(seconds / 60) })
}

/** The routes from this host to the Thread networks of the home, and why there are none. */
export function ThreadCard() {
  const thread = useQuery({
    queryKey: ["thread-routes"],
    queryFn: api.threadRoutes,
    refetchInterval: 60_000,
    retry: false,
  })
  const data = thread.data
  if (!data) return null
  const routes = data.routes
  const state = !data.available ? "off" : routes.length ? "ok" : "none"
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div className="grid gap-1.5">
          <CardTitle>{t("Réseau Thread")}</CardTitle>
          <CardDescription>
            {t(
              "Les appareils Thread passent par le routeur de bordure de la maison."
            )}
          </CardDescription>
        </div>
        <span className="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs">
          <span
            className={cn(
              "size-2 rounded-full",
              state === "ok"
                ? "bg-emerald-500"
                : state === "none"
                  ? "bg-amber-500"
                  : "bg-muted-foreground"
            )}
          />
          {state === "ok"
            ? t("Joignable")
            : state === "none"
              ? t("Aucune route")
              : t("Service arrêté")}
        </span>
      </CardHeader>
      <CardContent className="grid gap-2">
        {routes.map((r, i) => (
          <div key={r.prefix} className="grid gap-1 rounded-2xl border p-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <b className="text-sm">
                {routes.length > 1
                  ? t("Réseau Thread {n}", { n: i + 1 })
                  : t("Réseau Thread")}
              </b>
              <span className="text-xs text-muted-foreground">
                {left(r.expires_in)}
              </span>
            </div>
            <span className="font-mono text-sm break-all">{r.prefix}</span>
            <span className="text-xs text-muted-foreground">
              {t("Par le routeur de bordure {router} · interface {name}", {
                router: r.router,
                name: r.interface,
              })}
            </span>
          </div>
        ))}
        {routes.length > 1 && (
          <p className="text-sm text-muted-foreground">
            {t(
              "Plusieurs réseaux Thread distincts : les appareils de chacun ne se voient pas entre eux. Mieux vaut n'en garder qu'un."
            )}
          </p>
        )}
        {state === "none" && (
          <p className="text-sm text-muted-foreground">
            {t(
              "Aucun routeur de bordure Thread ne s'est annoncé sur le réseau local. Vérifiez qu'une enceinte, un boîtier TV ou un coordinateur faisant routeur de bordure est allumé sur le même réseau que Breezone, et que l'IPv6 est activé sur la box."
            )}
          </p>
        )}
        {state === "off" && (
          <p className="text-sm text-muted-foreground">
            {t(
              "Le service Thread n'est pas lancé. Sur certains serveurs, les appareils Thread restent injoignables sans lui : il pose les routes que les routeurs de bordure annoncent. Il démarre avec le profil Matter du fichier docker-compose."
            )}
          </p>
        )}
        {state !== "ok" && (
          <div className="flex flex-wrap gap-2">
            {state === "off" && (
              <Button asChild>
                <a href={GUIDE} target="_blank" rel="noreferrer">
                  <ExternalLink /> {t("Ouvrir le guide")}
                </a>
              </Button>
            )}
            <Button
              variant="outline"
              disabled={thread.isFetching}
              onClick={() => thread.refetch()}
            >
              <RefreshCw className={thread.isFetching ? "animate-spin" : ""} />
              {t("Réessayer")}
            </Button>
          </div>
        )}
      </CardContent>
    </Card>
  )
}
