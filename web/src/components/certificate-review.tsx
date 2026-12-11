import { Loader2, ShieldAlert } from "lucide-react"
import type { CertificateInfo } from "@/lib/api"
import { dateTime } from "@/lib/format"
import { t } from "@/lib/i18n"
import { Button } from "@/components/ui/button"

/** `ab12…` → `AB:12:…`, as browsers show certificate fingerprints. */
function fingerprintText(fp: string) {
  return fp.toUpperCase().match(/.{2}/g)?.join(":") ?? fp
}

/** Review of an HTTPS certificate that fails the usual checks, before trusting it. */
export function CertificateReview({
  certificate,
  reason,
  note,
  host,
  pending,
  onTrust,
  onCancel,
}: {
  certificate: CertificateInfo
  reason?: string
  /** What trusting it does (another Breezone server by default). */
  note?: string
  host: string
  pending: boolean
  onTrust: () => void
  onCancel?: () => void
}) {
  return (
    <div className="grid gap-3 rounded-2xl border border-destructive/50 bg-destructive/5 p-3 text-sm">
      <div className="flex items-start gap-2">
        <ShieldAlert className="mt-0.5 size-4 shrink-0 text-destructive" />
        <div>
          <p className="font-medium">{t("Certificat HTTPS non valide")}</p>
          {reason && <p className="text-muted-foreground">{reason}</p>}
        </div>
      </div>
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
        <dt className="text-muted-foreground">{t("Adresse")}</dt>
        <dd className="break-all">{host}</dd>
        <dt className="text-muted-foreground">{t("Délivré à")}</dt>
        <dd className="break-all">{certificate.subject ?? "—"}</dd>
        <dt className="text-muted-foreground">{t("Valable pour")}</dt>
        <dd className="break-all">
          {certificate.names.length ? certificate.names.join(", ") : "—"}
        </dd>
        <dt className="text-muted-foreground">{t("Émis par")}</dt>
        <dd className="break-all">
          {certificate.self_signed
            ? t("lui-même (auto-signé)")
            : (certificate.issuer ?? "—")}
        </dd>
        <dt className="text-muted-foreground">{t("Valable")}</dt>
        <dd>
          {certificate.not_before
            ? t("du {date}", { date: dateTime(certificate.not_before) }) + " "
            : ""}
          {certificate.not_after
            ? t("au {date}", { date: dateTime(certificate.not_after) })
            : ""}
        </dd>
        <dt className="text-muted-foreground">{t("Empreinte SHA-256")}</dt>
        <dd className="font-mono break-all">
          {fingerprintText(certificate.fingerprint)}
        </dd>
      </dl>
      <p className="text-xs text-muted-foreground">
        {note ??
          t(
            "Faites confiance à ce certificat seulement si vous savez pourquoi il n'est pas valide (par exemple un certificat du NAS qui ne couvre pas ce nom). Pour en être sûr, comparez l'empreinte avec celle affichée par votre navigateur sur cette adresse. Breezone n'acceptera ensuite que ce certificat précis et vous redemandera votre accord s'il change."
          )}
      </p>
      <div className="flex flex-wrap justify-end gap-2">
        {onCancel && (
          <Button size="sm" variant="ghost" onClick={onCancel}>
            {t("Annuler")}
          </Button>
        )}
        <Button
          size="sm"
          variant="destructive"
          onClick={onTrust}
          disabled={pending}
        >
          {pending && <Loader2 className="animate-spin" />}
          {t("Faire confiance à ce certificat")}
        </Button>
      </div>
    </div>
  )
}
