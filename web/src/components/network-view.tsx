import { useEffect, useRef, useState } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { Loader2, Plus, RefreshCw } from "lucide-react"
import { toast } from "sonner"
import type { DeviceView } from "@/lib/api"
import { api } from "@/lib/api"
import { errorText, relativeTime } from "@/lib/format"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import {
  meshTree,
  type MeshLink,
  type MeshNode,
  type Placed,
} from "@/lib/network"
import { Confirm } from "@/components/confirm"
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
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"

/** A Z-Wave network rather than Matter: its hub says so. */
function isZWave(gateway: DeviceView) {
  const nodes = gateway.state?.nodes
  return (
    Array.isArray(nodes) &&
    nodes.some(
      (n) =>
        typeof n === "object" &&
        n !== null &&
        (n as MeshNode).role === "hub" &&
        (n as MeshNode).network === "zwave"
    )
  )
}

/** An action on the network of a gateway, then the devices read again. */
function useMeshAction(gateway: DeviceView) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: ({
      action,
      params = {},
    }: {
      action: "scan" | "add" | "ping" | "remove"
      params?: Record<string, unknown>
    }) => api.act(gateway.id, "network.mesh", action, params),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
}

/** Adding a device with its pairing code, for the gateways that can. */
export function AddNetworkDevice({ gateway }: { gateway: DeviceView }) {
  const [open, setOpen] = useState(false)
  const [code, setCode] = useState("")
  const act = useMeshAction(gateway)
  const adding = gateway.state?.adding
  const before = useRef(adding)
  useEffect(() => {
    if (before.current === "running" && adding === "no") {
      toast.success(t("Appareil ajouté"))
      setOpen(false)
      setCode("")
    }
    before.current = adding
  }, [adding])
  if (typeof adding !== "string") return null
  const zwave = isZWave(gateway)
  const reason = gateway.state?.add_error
  return (
    <>
      <Button onClick={() => setOpen(true)}>
        <Plus /> {t("Ajouter un appareil")}
      </Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {zwave
                ? t("Ajouter un appareil Z-Wave")
                : t("Ajouter un appareil Matter")}
            </DialogTitle>
            <DialogDescription>
              {adding === "running"
                ? zwave
                  ? t(
                      "En attente de l'appareil : appuyez sur son bouton d'inclusion (souvent trois appuis rapides, voir sa notice). Breezone écoute pendant une minute."
                    )
                  : t(
                      "Ajout en cours… cela peut prendre jusqu'à trois minutes. Laissez l'appareil allumé."
                    )
                : zwave
                  ? t(
                      "Pour un appareil sécurisé (S2), donnez son code PIN : les 5 chiffres soulignés sur son étiquette. Pour SmartStart, le texte de son QR code (90…) : il s'ajoutera seul une fois branché. Sinon, laissez vide."
                    )
                  : t(
                      "L'appareil doit déjà être sur votre réseau. Ajoutez-le d'abord avec l'application de sa marque, puis choisissez « Partager » ou « Lier à un autre service »."
                    )}
            </DialogDescription>
          </DialogHeader>
          {adding === "running" ? (
            <Loader2 className="mx-auto animate-spin" />
          ) : (
            <form
              className="grid gap-3"
              onSubmit={(e) => {
                e.preventDefault()
                act.mutate({ action: "add", params: { code } })
              }}
            >
              {adding === "failed" && (
                <p className="text-sm text-destructive">
                  {zwave && reason === "PIN"
                    ? t(
                        "Cet appareil demande son code PIN (5 chiffres sur son étiquette) : réessayez avec."
                      )
                    : zwave
                      ? t(
                          "L'appareil n'a pas été ajouté. Rapprochez-le du contrôleur et réessayez ; un appareil qui appartenait à un autre réseau doit d'abord en être retiré."
                        )
                      : t(
                          "L'appareil n'a pas été ajouté. Vérifiez qu'il est sur le même réseau et que le partage est encore ouvert."
                        )}
                  {typeof reason === "string" && reason !== "PIN" && (
                    <span className="block text-muted-foreground">
                      {reason}
                    </span>
                  )}
                </p>
              )}
              <Input
                value={code}
                onChange={(e) => setCode(e.target.value)}
                aria-label={t("Code d'appairage")}
                placeholder={zwave ? "12345" : "1234-567-8901"}
              />
              {!zwave && (
                <p className="text-sm text-muted-foreground">
                  {t(
                    "Les 11 chiffres donnés par l'application, ou le texte du QR code (MT:…)."
                  )}
                </p>
              )}
              <Button
                type="submit"
                disabled={(!zwave && !code.trim()) || act.isPending}
              >
                {t("Ajouter")}
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </>
  )
}

const STROKE: Record<string, { className: string; dash?: string }> = {
  strong: { className: "stroke-emerald-500" },
  medium: { className: "stroke-amber-500", dash: "7 5" },
  weak: { className: "stroke-destructive", dash: "2 5" },
}

function strengthText(strength?: string) {
  if (strength === "strong") return t("Bon signal")
  if (strength === "medium") return t("Signal moyen")
  if (strength === "weak") return t("Signal faible")
  return t("Signal inconnu")
}

export function NetworkView({
  gateway,
  devices,
}: {
  gateway: DeviceView
  devices: DeviceView[]
}) {
  const act = useMeshAction(gateway)
  const [selected, setSelected] = useState<string>()
  const state = gateway.state ?? {}
  const nodes = (state.nodes ?? []) as MeshNode[]
  const links = (state.links ?? []) as MeshLink[]
  const scanning = state.scanning === true
  const scannedAt =
    typeof state.scanned_at === "number" ? state.scanned_at : null
  // Surveyed when first opened; after that on demand, as it loads the network.
  const asked = useRef(false)
  useEffect(() => {
    if (asked.current || scannedAt !== null || scanning) return
    asked.current = true
    act.mutate({ action: "scan" })
  }, [act, scannedAt, scanning])

  const named = (node: MeshNode) => {
    const own = node.ref
      ? devices.filter(
          (d) =>
            d.id !== gateway.id &&
            typeof d.reference === "string" &&
            (d.reference === node.ref || d.reference.startsWith(`${node.ref}/`))
        )
      : []
    if (own.length > 0)
      return own.length > 1 ? `${own[0].name} +${own.length - 1}` : own[0].name
    if (node.role === "hub") {
      if (node.network === "zigbee") return t("Coordinateur")
      if (node.network === "zwave") return t("Contrôleur Z-Wave")
      if (node.network === "thread") return t("Routeur de bordure Thread")
      return t("Point d'accès Wi-Fi")
    }
    return t("Autre appareil")
  }
  const kind = (node: MeshNode) =>
    [
      node.network === "thread"
        ? "Thread"
        : node.network === "wifi"
          ? "Wi-Fi"
          : null,
      node.role === "router" ? t("relais") : null,
      node.online ? null : t("injoignable"),
    ]
      .filter(Boolean)
      .join(" · ")

  const tree = meshTree(nodes, links)
  // The nodes no link reaches make the last row.
  const deepest = Math.max(0, ...tree.map((p) => p.depth))
  const rows: Placed[][] = []
  for (const p of tree)
    (rows[p.depth < 0 ? deepest + 1 : p.depth] ??= []).push(p)
  const shown = rows.filter(Boolean)
  const width = Math.max(640, ...shown.map((r) => r.length * 140))
  const at = new Map(
    shown.flatMap((row, y) =>
      row.map(
        (p, x) =>
          [
            p.node.id,
            { x: ((x + 0.5) * width) / row.length, y: 40 + y * 110 },
          ] as const
      )
    )
  )
  const picked = tree.find((p) => p.node.id === selected)
  const canManage = typeof state.adding === "string" && !!picked?.node.ref
  const zwave = isZWave(gateway)

  return (
    <div className="grid gap-4">
      <Card className="rounded-3xl">
        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
          <div className="grid gap-1.5">
            <CardTitle>{t("Maillage")}</CardTitle>
            <CardDescription>
              {scanning
                ? t("Interrogation du réseau… cela peut prendre une minute.")
                : scannedAt !== null
                  ? t("Relevé {when}", { when: relativeTime(scannedAt) })
                  : t("Pas encore de relevé.")}
            </CardDescription>
          </div>
          <Button
            variant="outline"
            size="sm"
            disabled={scanning || act.isPending}
            onClick={() => act.mutate({ action: "scan" })}
          >
            <RefreshCw className={scanning ? "animate-spin" : ""} />
            {t("Actualiser")}
          </Button>
        </CardHeader>
        <CardContent className="grid gap-3">
          <div className="hidden overflow-x-auto sm:block">
            <svg
              viewBox={`0 0 ${width} ${shown.length * 110}`}
              style={{ minWidth: width > 640 ? width : undefined }}
              className="mx-auto w-full max-w-3xl"
            >
              {links.map((l) => {
                const a = at.get(l.source)
                const b = at.get(l.target)
                const style = STROKE[l.strength ?? ""]
                return a && b ? (
                  <line
                    key={`${l.source}-${l.target}`}
                    x1={a.x}
                    y1={a.y}
                    x2={b.x}
                    y2={b.y}
                    strokeWidth={2.5}
                    strokeDasharray={style?.dash}
                    className={style?.className ?? "stroke-border"}
                  />
                ) : null
              })}
              {tree.map(({ node }) => {
                const p = at.get(node.id)!
                return (
                  <g
                    key={node.id}
                    role="button"
                    tabIndex={0}
                    aria-label={named(node)}
                    className="cursor-pointer outline-none"
                    onClick={() => setSelected(node.id)}
                    onKeyDown={(e) => e.key === "Enter" && setSelected(node.id)}
                  >
                    <circle
                      cx={p.x}
                      cy={p.y}
                      r={node.role === "hub" ? 18 : 13}
                      strokeWidth={node.id === selected ? 4 : 2}
                      strokeDasharray={node.online ? undefined : "3 3"}
                      className={cn(
                        node.role === "hub" ? "fill-primary" : "fill-card",
                        !node.online
                          ? "stroke-destructive"
                          : node.role === "end"
                            ? "stroke-border"
                            : "stroke-primary"
                      )}
                    />
                    <text
                      x={p.x}
                      y={p.y + 34}
                      textAnchor="middle"
                      className="fill-foreground stroke-card stroke-[4px] text-xs [paint-order:stroke]"
                    >
                      {named(node)}
                    </text>
                    <text
                      x={p.x}
                      y={p.y + 48}
                      textAnchor="middle"
                      className="fill-muted-foreground stroke-card stroke-[4px] text-[11px] [paint-order:stroke]"
                    >
                      {kind(node)}
                    </text>
                  </g>
                )
              })}
            </svg>
          </div>
          {/* A mesh drawn on a phone is unreadable: a list, each node under its relay. */}
          <ul className="grid gap-2 sm:hidden">
            {tree.map((p) => (
              <li
                key={p.node.id}
                style={{ marginLeft: Math.max(0, p.depth) * 24 }}
              >
                <button
                  type="button"
                  onClick={() => setSelected(p.node.id)}
                  className="flex w-full items-center justify-between gap-3 rounded-2xl border p-3 text-left"
                >
                  <span className="min-w-0">
                    <b className="block truncate">{named(p.node)}</b>
                    <span className="text-sm text-muted-foreground">
                      {kind(p.node)}
                    </span>
                  </span>
                  {p.link && (
                    <span className="shrink-0 text-sm">
                      {strengthText(p.link.strength)}
                    </span>
                  )}
                </button>
              </li>
            ))}
          </ul>
          <p className="hidden text-sm text-muted-foreground sm:block">
            {t(
              "Trait plein : bon signal. Tirets : moyen. Pointillés : faible. Cercle coloré : relaie le réseau."
            )}
          </p>
        </CardContent>
      </Card>
      {picked && (
        <Card className="rounded-3xl">
          <CardHeader>
            <CardTitle>{named(picked.node)}</CardTitle>
            <CardDescription>
              {[
                kind(picked.node),
                picked.parent &&
                  t("passe par {name}", {
                    name: named(nodes.find((n) => n.id === picked.parent)!),
                  }),
                picked.link && strengthText(picked.link.strength),
              ]
                .filter(Boolean)
                .join(" · ")}
            </CardDescription>
          </CardHeader>
          {canManage && (
            <CardContent className="flex flex-wrap gap-2">
              {!zwave && (
                <Button
                  variant="outline"
                  onClick={() =>
                    act.mutate({
                      action: "ping",
                      params: { node: picked.node.ref },
                    })
                  }
                >
                  {t("Tester la connexion")}
                </Button>
              )}
              <Confirm
                title={
                  zwave
                    ? t("Retirer « {name} » de Z-Wave ?", {
                        name: named(picked.node),
                      })
                    : t("Retirer « {name} » de Matter ?", {
                        name: named(picked.node),
                      })
                }
                description={
                  zwave
                    ? picked.node.online
                      ? t(
                          "Breezone lance le retrait : appuyez sur le bouton d'inclusion de l'appareil dans la minute."
                        )
                      : t(
                          "L'appareil ne répond plus : le contrôleur l'oublie directement."
                        )
                    : t(
                        "L'appareil quitte le réseau Matter de Breezone. Pour le retrouver, il faudra l'ajouter de nouveau avec un code."
                      )
                }
                onConfirm={() => {
                  act.mutate({
                    action: "remove",
                    params: { node: picked.node.ref },
                  })
                  setSelected(undefined)
                }}
              >
                <Button variant="outline">
                  {zwave ? t("Retirer de Z-Wave") : t("Retirer de Matter")}
                </Button>
              </Confirm>
            </CardContent>
          )}
        </Card>
      )}
    </div>
  )
}
