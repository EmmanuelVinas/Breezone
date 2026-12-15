import { useState } from "react"
import { useNavigate } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Check } from "lucide-react"
import { toast } from "sonner"
import { api, currentUser } from "@/lib/api"
import { firstSteps, type FirstStepId } from "@/lib/first-steps"
import { t, tn } from "@/lib/i18n"
import { useChosenInstallation } from "@/lib/selected-installation"
import { errorText } from "@/lib/format"
import { ConnectPhoneDialog } from "@/components/connect-phone"
import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

const TEXTS: Record<
  FirstStepId,
  { title: string; detail: string; action: string; to?: string }
> = {
  device: {
    title: t("Ajouter un premier appareil"),
    detail: t("Breezone cherche ce qui est branché sur votre réseau"),
    action: t("Ajouter"),
    to: "/settings?tab=modules",
  },
  rooms: {
    title: t("Ranger les appareils par pièce"),
    detail: t(
      "Chaque appareil dans sa pièce, pour les retrouver d'un coup d'œil"
    ),
    action: t("Ranger"),
    to: "/settings?tab=rooms",
  },
  routine: {
    title: t("Créer une routine"),
    detail: t(
      "Par exemple « Je pars » : tout éteindre et baisser le chauffage"
    ),
    action: t("Créer"),
    to: "/routines",
  },
  automation: {
    title: t("Créer une automatisation"),
    detail: t("Par exemple : allumer l'entrée au coucher du soleil"),
    action: t("Créer"),
    to: "/routines",
  },
  app: {
    title: t("Installer l'appli sur votre téléphone"),
    detail: t("Scannez le code pour vous connecter sans rien taper"),
    action: t("Afficher le code"),
  },
  invite: {
    title: t("Inviter quelqu'un de la maison"),
    detail: t("Chacun son compte et ses droits"),
    action: t("Inviter"),
    to: "/settings?tab=users",
  },
}

/**
 * The « Premiers pas » of the installation chosen, at the top of the overview: each step is ticked
 * once done, and the card goes once they all are, or when hidden.
 */
export function FirstStepsCard() {
  const qc = useQueryClient()
  const navigate = useNavigate()
  const admin = currentUser()?.role === "admin"
  const me = useQuery({ queryKey: ["me"], queryFn: api.me, staleTime: 60_000 })
  const installation = useChosenInstallation()
  const installations = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    staleTime: 60_000,
  })
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const routines = useQuery({ queryKey: ["routines"], queryFn: api.routines })
  const automations = useQuery({
    queryKey: ["automations"],
    queryFn: api.automations,
  })
  const sessions = useQuery({ queryKey: ["sessions"], queryFn: api.sessions })
  const users = useQuery({
    queryKey: ["users"],
    queryFn: api.users,
    enabled: admin,
  })
  const [phone, setPhone] = useState(false)
  const hide = useMutation({
    mutationFn: () => api.setFirstStepsHidden(true),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["me"] }),
    onError: (e) => toast.error(errorText(e)),
  })

  const ready =
    me.isSuccess &&
    installations.isSuccess &&
    devices.isSuccess &&
    routines.isSuccess &&
    automations.isSuccess &&
    sessions.isSuccess &&
    (!admin || users.isSuccess)
  if (!ready || me.data.first_steps_hidden) return null
  const steps = firstSteps({
    installation,
    installations: installations.data,
    devices: devices.data,
    routines: routines.data,
    automations: automations.data,
    sessions: sessions.data,
    users: admin ? (users.data ?? []) : null,
  }).filter((s) => admin || (s.id !== "device" && s.id !== "rooms"))
  const done = steps.filter((s) => s.done).length
  if (done === steps.length) return null

  return (
    <section className="mb-6 flex flex-col gap-4 rounded-3xl border border-primary/35 bg-card bg-[radial-gradient(40rem_12rem_at_0%_0%,color-mix(in_oklch,var(--primary)_14%,transparent),transparent_70%)] p-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="font-heading text-lg font-semibold">
            {t("Premiers pas")}
          </h2>
          <p className="text-sm text-muted-foreground">
            {tn(
              steps.length - done,
              "{done} sur {total} · encore {n} étape",
              "{done} sur {total} · encore {n} étapes",
              { done, total: steps.length }
            )}
          </p>
        </div>
        <Button
          variant="ghost"
          size="sm"
          disabled={hide.isPending}
          onClick={() => hide.mutate()}
        >
          {t("Masquer")}
        </Button>
      </div>
      <div
        className="h-1.5 overflow-hidden rounded-full bg-muted"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={steps.length}
        aria-valuenow={done}
        aria-label={t("Premiers pas")}
      >
        <div
          className="h-full rounded-full bg-primary transition-all"
          style={{ width: `${(done / steps.length) * 100}%` }}
        />
      </div>
      <ul className="flex flex-col">
        {steps.map((s) => {
          const text = TEXTS[s.id]
          return (
            <li
              key={s.id}
              className="flex items-center gap-3 border-b border-border/60 py-3 last:border-b-0"
            >
              <span
                className={cn(
                  "inline-flex size-6 flex-none items-center justify-center rounded-full border-2",
                  s.done
                    ? "border-success bg-success text-background"
                    : "border-input"
                )}
                aria-hidden
              >
                {s.done && <Check className="size-3.5" strokeWidth={3} />}
              </span>
              <div className={cn("min-w-0 flex-1", s.done && "opacity-55")}>
                <div
                  className={cn(
                    "text-sm font-medium",
                    s.done && "line-through"
                  )}
                >
                  {text.title}
                </div>
                <div className="text-xs text-muted-foreground">
                  {text.detail}
                </div>
              </div>
              {!s.done && (
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => (text.to ? navigate(text.to) : setPhone(true))}
                >
                  {text.action}
                </Button>
              )}
            </li>
          )
        })}
      </ul>
      <ConnectPhoneDialog
        username={me.data.username}
        open={phone}
        onOpenChange={setPhone}
      />
    </section>
  )
}
