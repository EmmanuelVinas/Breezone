import { useState, type ReactNode } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2, ShieldAlert } from "lucide-react"
import { Link } from "react-router"
import { toast } from "sonner"
import {
  api,
  ApiError,
  currentUser,
  type BreezoneNode,
  type CertificateInfo,
} from "@/lib/api"
import { dateTime, errorText, relativeTime } from "@/lib/format"
import { t } from "@/lib/i18n"
import type { Notice } from "@/components/notice"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"

/** `ab12…` → `AB:12:…`, as browsers show certificate fingerprints. */
const fingerprintText = (fp: string) =>
  fp.toUpperCase().match(/.{2}/g)?.join(":") ?? fp

/** What a linked server that does not answer says. */
function problem(node: BreezoneNode): string | null {
  const name = node.name
  switch (node.status.state) {
    case "certificate":
      return node.certificate_pinned
        ? t("« {name} » a changé de certificat", { name })
        : t("Le certificat de « {name} » n'est pas valide", { name })
    case "offline":
    case "error":
      return t("« {name} » ne répond pas", { name })
    case "revoked":
      return t("« {name} » a révoqué son partage", { name })
    case "expired":
      return t("Le partage de « {name} » a expiré", { name })
    default:
      return null
  }
}

/** One notice per linked server in trouble (its devices are no longer updated), and the window
 * to review a certificate that changed. */
export function useNodeNotices(): { notices: Notice[]; dialog: ReactNode } {
  const admin = currentUser()?.role === "admin"
  const nodes = useQuery({
    queryKey: ["nodes"],
    queryFn: api.nodes,
    refetchInterval: 30_000,
  })
  const [reviewing, setReviewing] = useState<BreezoneNode | null>(null)
  const notices = (nodes.data ?? []).flatMap((n): Notice[] => {
    const title = problem(n)
    if (!title) return []
    const certificate = n.status.state === "certificate"
    return [
      {
        key: `node-${n.id}`,
        title,
        icon: certificate ? ShieldAlert : undefined,
        text: t(
          "Ses appareils ne sont plus mis à jour (dernière réponse {when}).",
          { when: relativeTime(n.status.last_seen) }
        ),
        action: !certificate ? (
          admin && (
            <Button size="sm" variant="ghost" asChild>
              <Link to="/settings?tab=servers">{t("Réglages › Serveurs")}</Link>
            </Button>
          )
        ) : admin ? (
          <Button
            size="sm"
            className="bg-amber-400 text-black hover:bg-amber-300"
            onClick={() => setReviewing(n)}
          >
            <ShieldAlert /> {t("Examiner")}
          </Button>
        ) : (
          <span className="text-xs text-muted-foreground">
            {t("Prévenez un administrateur de ce serveur.")}
          </span>
        ),
      },
    ]
  })
  const dialog = reviewing && (
    <CertificateDialog node={reviewing} onClose={() => setReviewing(null)} />
  )
  return { notices, dialog }
}

function Fields({ certificate }: { certificate: CertificateInfo }) {
  return (
    <dl className="grid gap-1 text-xs">
      <dt className="text-muted-foreground">{t("Émis par")}</dt>
      <dd className="break-all">
        {certificate.self_signed
          ? t("lui-même (auto-signé)")
          : (certificate.issuer ?? "—")}
      </dd>
      <dt className="text-muted-foreground">{t("Valable jusqu'au")}</dt>
      <dd>{certificate.not_after ? dateTime(certificate.not_after) : "—"}</dd>
      <dt className="text-muted-foreground">{t("Empreinte SHA-256")}</dt>
      <dd className="font-mono break-all">
        {fingerprintText(certificate.fingerprint)}
      </dd>
    </dl>
  )
}

/** The certificate the server presents now, next to the one trusted so far, before trusting it. */
function CertificateDialog({
  node,
  onClose,
}: {
  node: BreezoneNode
  onClose: () => void
}) {
  const qc = useQueryClient()
  const [presented, setPresented] = useState<CertificateInfo | null>(null)
  const current = useQuery({
    queryKey: ["node-certificate", node.id],
    queryFn: () => api.nodeCertificate(node.id),
    retry: false,
  })
  const certificate = presented ?? current.data?.certificate ?? null
  const trust = useMutation({
    mutationFn: (fingerprint: string) =>
      api.trustNodeCertificate(node.id, fingerprint),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["nodes"] })
      toast.success(t("Certificat de « {name} » accepté", { name: node.name }))
      onClose()
    },
    onError: (e) => {
      // It changed meanwhile: show the new one.
      const c = e instanceof ApiError ? e.data.certificate : null
      if (c && typeof c === "object") setPresented(c as CertificateInfo)
      toast.error(errorText(e))
    },
  })
  const name = node.name
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{problem(node)}</DialogTitle>
          <DialogDescription>
            {t(
              "Ses appareils ne sont plus mis à jour. Ce serveur refuse de lui parler tant que vous n'avez pas examiné son certificat."
            )}
          </DialogDescription>
        </DialogHeader>
        <p className="text-sm text-muted-foreground">
          {t(
            "Le certificat de « {name} » n'est pas signé par une autorité reconnue : ce serveur n'accepte donc que celui que vous avez approuvé. Un renouvellement par une autorité (Let's Encrypt…) est accepté tout seul.",
            { name }
          )}
        </p>
        {current.isLoading ? (
          <div className="flex justify-center p-6">
            <Loader2 className="animate-spin" />
          </div>
        ) : current.error ? (
          <p className="text-sm text-destructive">{errorText(current.error)}</p>
        ) : (
          certificate && (
            <div className="grid gap-3 sm:grid-cols-2">
              <div className="grid content-start gap-2 rounded-2xl border p-3">
                <span className="text-xs font-semibold">
                  {t("Accepté jusqu'ici")}
                </span>
                <dl className="grid gap-1 text-xs">
                  <dt className="text-muted-foreground">
                    {t("Empreinte SHA-256")}
                  </dt>
                  <dd className="font-mono break-all">
                    {current.data?.pinned
                      ? fingerprintText(current.data.pinned)
                      : t("aucun (vérification HTTPS habituelle)")}
                  </dd>
                </dl>
              </div>
              <div className="grid content-start gap-2 rounded-2xl border border-amber-400/45 p-3">
                <span className="text-xs font-semibold">
                  {t("Présenté maintenant")}
                </span>
                <Fields certificate={certificate} />
              </div>
            </div>
          )
        )}
        <p className="rounded-2xl border border-amber-400/30 bg-amber-400/10 p-3 text-sm">
          {t(
            "Si vous venez de régénérer le certificat de « {name} » (mise à jour du NAS, nouvelle installation), faites confiance au nouveau. Sinon, ne le faites pas : quelqu'un pourrait se faire passer pour « {name} ». Comparez l'empreinte avec celle que votre navigateur affiche sur l'adresse de « {name} ».",
            { name }
          )}
        </p>
        <DialogFooter className="flex-wrap gap-2">
          <Button variant="ghost" onClick={onClose}>
            {t("Plus tard")}
          </Button>
          <Button variant="outline" asChild>
            <Link to="/settings?tab=servers" onClick={onClose}>
              {t("Réglages › Serveurs")}
            </Link>
          </Button>
          <Button
            disabled={!certificate || trust.isPending}
            onClick={() => certificate && trust.mutate(certificate.fingerprint)}
          >
            {trust.isPending && <Loader2 className="animate-spin" />}
            {t("Faire confiance au nouveau")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
