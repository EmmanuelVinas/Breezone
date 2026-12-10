import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import type { Retention } from "@/lib/api"
import { api } from "@/lib/api"
import { errorText, number } from "@/lib/format"
import { t } from "@/lib/i18n"
import { ConfirmDialog } from "@/components/confirm"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"

const HISTORY_CHOICES = [30, 60, 90, 180, 365, 730, 1825]
const EVENTS_CHOICES = [7, 30, 90, 180, 365]

function period(days: number) {
  if (days === 365) return t("1 an")
  if (days % 365 === 0) return t("{n} ans", { n: days / 365 })
  if (days >= 60 && days % 30 === 0) return t("{n} mois", { n: days / 30 })
  return t("{n} jours", { n: days })
}

const megabytes = (bytes: number) =>
  t("{n} Mo", { n: number(bytes / 1_000_000, bytes < 10_000_000 ? 1 : 0) })

function DaysSelect({
  id,
  value,
  fallback,
  choices,
  disabled,
  onChange,
}: {
  id: string
  value: number
  fallback: number
  choices: number[]
  disabled: boolean
  onChange: (days: number) => void
}) {
  const all = [...new Set([...choices, value, fallback])].sort((a, b) => a - b)
  return (
    <Select
      value={String(value)}
      onValueChange={(v) => onChange(Number(v))}
      disabled={disabled}
    >
      <SelectTrigger id={id} className="w-56">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {all.map((d) => (
          <SelectItem key={d} value={String(d)}>
            {d === fallback
              ? t("{period} (par défaut)", { period: period(d) })
              : period(d)}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/** How long the history and the log are kept, and how big the database is (administrators). */
export function HistoryRetention() {
  const qc = useQueryClient()
  const view = useQuery({
    queryKey: ["system-history"],
    queryFn: api.historyRetention,
  })
  // A shorter retention deletes history: asked first.
  const [shorter, setShorter] = useState<Retention | null>(null)
  const save = useMutation({
    mutationFn: api.setHistoryRetention,
    onSuccess: (v) => {
      qc.setQueryData(["system-history"], v)
      toast.success(t("Durée de conservation enregistrée"))
    },
    onError: (e) => toast.error(errorText(e)),
  })

  const v = view.data
  const change = (next: Retention) => {
    if (!v) return
    if (
      next.history_days < v.history_days ||
      next.events_days < v.events_days
    ) {
      setShorter(next)
    } else {
      save.mutate(next)
    }
  }

  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Historique")}</CardTitle>
        <CardDescription>
          {t(
            "Combien de temps Breezone garde le détail des relevés et le journal. Au-delà, les courbes restent disponibles en moyennes par heure, puis par jour sans limite."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-5">
        {!v ? (
          <Skeleton className="h-32 w-full" />
        ) : (
          <>
            <div className="grid gap-2">
              <Label htmlFor="retention-history">
                {t("Détail des relevés")}
              </Label>
              <DaysSelect
                id="retention-history"
                value={v.history_days}
                fallback={v.defaults.history_days}
                choices={HISTORY_CHOICES}
                disabled={save.isPending}
                onChange={(d) => change({ ...v, history_days: d })}
              />
              <p className="text-sm text-muted-foreground">
                {t(
                  "Un point toutes les quelques minutes par appareil et par zone. Moyennes par heure gardées {period}.",
                  { period: period(v.hourly_days) }
                )}
              </p>
            </div>
            <div className="grid gap-2">
              <Label htmlFor="retention-events">
                {t("Journal d'activité")}
              </Label>
              <DaysSelect
                id="retention-events"
                value={v.events_days}
                fallback={v.defaults.events_days}
                choices={EVENTS_CHOICES}
                disabled={save.isPending}
                onChange={(d) => change({ ...v, events_days: d })}
              />
            </div>
            <p className="text-sm text-muted-foreground">
              {t("Base de données : {size}", {
                size: megabytes(v.size.file_bytes + v.size.wal_bytes),
              })}
              {v.size.free_bytes >= 1_000_000 &&
                t(
                  " · dont {free} libérés, réutilisés par les prochains relevés",
                  { free: megabytes(v.size.free_bytes) }
                )}
            </p>
          </>
        )}
      </CardContent>
      <ConfirmDialog
        open={!!shorter}
        title={t("Raccourcir l'historique ?")}
        description={t(
          "Ce qui est plus ancien sera supprimé dans l'heure. Les moyennes par jour sont gardées."
        )}
        onConfirm={() => {
          if (shorter) save.mutate(shorter)
          setShorter(null)
        }}
        onCancel={() => setShorter(null)}
      />
    </Card>
  )
}
