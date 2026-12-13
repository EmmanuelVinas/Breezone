import { useState, type ReactNode } from "react"
import { TEMPO_COLOR, TEMPO_LABEL } from "@/lib/tempo"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  CalendarPlus,
  Euro,
  Info,
  History,
  Plus,
  Save,
  Trash2,
  Undo2,
} from "lucide-react"
import { toast } from "sonner"
import type {
  Contract,
  DayColor,
  ElectricityOffer,
  OffPeak,
  DayProfile,
  PriceView,
  Tariff,
  TariffCalendar,
  TariffView,
  TempoView,
  TraitField,
} from "@/lib/api"
import { api } from "@/lib/api"
import { useChosenInstallation } from "@/lib/selected-installation"
import { useOffers, usePrice, useTariff } from "./hooks"
import { DAY_LABEL, errorText, time } from "@/lib/format"
import { lang, locale, t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Confirm } from "@/components/confirm"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"
import {
  money,
  newProfileId,
  PROFILE_COLORS,
  problem,
  template,
  today,
} from "./model"
import { PriceInput, ProfileEditor } from "./profile-editor"

const COUNTRIES: [string, string][] = [
  ["FR", t("France")],
  ["BE", t("Belgique")],
  ["CH", t("Suisse")],
  ["ES", t("Espagne")],
  ["IT", t("Italie")],
  ["GB", t("Royaume-Uni")],
  ["DE", t("Allemagne")],
  ["NL", t("Pays-Bas")],
  ["AT", t("Autriche")],
  ["PT", t("Portugal")],
  ["LU", t("Luxembourg")],
]
const CURRENCY: Record<string, string> = { CH: "CHF", GB: "GBP" }
const POWERS = [3, 6, 9, 12, 15, 18, 24, 30, 36]
const COLORS = [
  ["blue", t("Bleu")],
  ["white", t("Blanc")],
  ["red", t("Rouge")],
] as const

/** A local day ("YYYY-MM-DD") moved by some days. */
function shiftDay(day: string, by: number) {
  const d = new Date(`${day}T12:00:00`)
  d.setDate(d.getDate() + by)
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`
}

function dayText(day: string) {
  return new Date(`${day}T12:00:00`).toLocaleDateString(locale(), {
    day: "numeric",
    month: "long",
    year: "numeric",
  })
}

/** The offer of a module a contract is on (none: prices of one's own, or the module is off). */
const offerOf = (offers: ElectricityOffer[], c: Contract) =>
  c.offer === "custom"
    ? undefined
    : offers.find(
        (o) => o.id === c.offer && (!c.module || o.module === c.module)
      )

const keyOf = (o: { module?: string | null; id: string }) =>
  `${o.module ?? ""}/${o.id}`

function Field({
  label,
  htmlFor,
  children,
}: {
  label: string
  htmlFor?: string
  children: React.ReactNode
}) {
  return (
    <div className="grid gap-1.5">
      <Label htmlFor={htmlFor}>{label}</Label>
      {children}
    </div>
  )
}

/** Today's and tomorrow's colours, and the red and white days left. */
function TempoTiles({ tempo }: { tempo: TempoView }) {
  const tile = (label: string, value: ReactNode, sub?: string) => (
    <div className="rounded-2xl bg-muted/60 px-3 py-2">
      <div className="text-xs text-muted-foreground">{label}</div>
      <div className="font-semibold">{value}</div>
      {sub && <div className="text-xs text-muted-foreground">{sub}</div>}
    </div>
  )
  const color = (c: DayColor | null, unknown: string) =>
    c ? (
      <span className="inline-flex items-center gap-1.5">
        <span
          className="size-2.5 rounded-full"
          style={{ background: TEMPO_COLOR[c] }}
        />
        {TEMPO_LABEL[c]}
      </span>
    ) : (
      <span className="text-muted-foreground">{unknown}</span>
    )
  return (
    <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
      {tile(t("Aujourd'hui"), color(tempo.today, t("inconnu")))}
      {tile(
        t("Demain"),
        color(tempo.tomorrow, t("pas encore annoncé")),
        tempo.tomorrow ? undefined : t("annoncé dans la matinée")
      )}
      {tile(t("Jours rouges restants"), tempo.red_left, t("sur 22"))}
      {tile(t("Jours blancs restants"), tempo.white_left, t("sur 43"))}
    </div>
  )
}

/** The price now and the Tempo colours of today and tomorrow, small (a quarter of a row). */
export function PriceCompact({
  price,
  className,
}: {
  price: PriceView
  className?: string
}) {
  const now = price.now
  if (!now) return null
  const day = (label: string, c: DayColor | null | undefined) => (
    <div className="min-w-0">
      <div className="text-xs text-muted-foreground">{label}</div>
      <div className="flex items-center gap-1.5 text-sm font-medium">
        <span
          className={cn("size-2.5 shrink-0 rounded-full", !c && "bg-muted")}
          style={c ? { background: TEMPO_COLOR[c] } : undefined}
        />
        <span className="truncate">
          {c ? TEMPO_LABEL[c] : t("pas encore annoncé")}
        </span>
      </div>
    </div>
  )
  return (
    <Card className={cn("rounded-3xl", className)}>
      <CardContent className="grid h-full content-start gap-1">
        <div className="flex items-center gap-2 text-sm font-medium text-primary">
          <Euro className="size-4" aria-hidden />
          {t("Prix maintenant")}
        </div>
        <div className="font-heading text-3xl font-semibold tabular-nums">
          {money(now.price, price.currency)}
          <span className="text-sm font-normal text-muted-foreground">
            {" "}
            / kWh
          </span>
        </div>
        <div className="truncate text-sm text-muted-foreground">
          {[now.slot, now.profile_name].filter(Boolean).join(" · ")}
        </div>
        {price.tempo && (
          <div className="mt-2 grid grid-cols-2 gap-3">
            {day(t("Aujourd'hui"), price.tempo.today)}
            {day(t("Demain"), price.tempo.tomorrow)}
          </div>
        )}
      </CardContent>
    </Card>
  )
}

/** The price now, and the stretches of the next 24 hours as a bar. */
export function PriceNow({
  price,
  tariff,
  className,
}: {
  price: PriceView
  tariff?: Tariff
  className?: string
}) {
  const now = price.now
  if (!now) return null
  const color = (id: string) =>
    tariff?.profiles.find((p) => p.id === id)?.color ?? PROFILE_COLORS[3]
  const periods = price.periods
  const first = periods[0]?.start ?? 0
  const span = (periods.at(-1)?.end ?? first + 1) - first
  const prices = periods.map((p) => p.price)
  const low = Math.min(...prices)
  const high = Math.max(...prices)
  const next = periods.find((p) => p.price !== now.price)
  return (
    <Card className={cn("rounded-3xl", className)}>
      <CardContent className="grid gap-4">
        <div className="flex flex-wrap items-center gap-4">
          <span className="grid size-14 place-items-center rounded-2xl bg-primary/15 text-primary">
            <Euro className="size-7" aria-hidden />
          </span>
          <div>
            <div className="text-sm text-muted-foreground">
              {t("Prix maintenant")}
            </div>
            <div className="font-heading text-3xl font-semibold tabular-nums">
              {money(now.price, price.currency)}
              <span className="text-base font-normal text-muted-foreground">
                {" "}
                / kWh
              </span>
            </div>
            <div className="text-sm text-muted-foreground">
              {[now.slot, now.profile_name].filter(Boolean).join(" · ")}
              {next &&
                ` · ${t("{slot} à {time} ({price})", {
                  slot: next.slot || t("changement"),
                  time: time(next.start),
                  price: money(next.price, price.currency),
                })}`}
            </div>
          </div>
        </div>
        {price.tempo && <TempoTiles tempo={price.tempo} />}
        {periods.length > 0 && (
          <div className="grid gap-1">
            <div className="text-xs text-muted-foreground">
              {t("Les 24 prochaines heures")}
            </div>
            <div className="flex h-7 overflow-hidden rounded-lg">
              {periods.map((p) => (
                <span
                  key={p.start}
                  title={`${time(p.start)} · ${p.slot} · ${money(p.price, price.currency)}`}
                  className="border-r border-background"
                  style={{
                    flex: p.end - p.start,
                    background: `color-mix(in oklch, ${color(p.profile)} ${high === low ? 32 : 14 + Math.round(((p.price - low) / (high - low)) * 30)}%, transparent)`,
                  }}
                />
              ))}
            </div>
            <div className="flex justify-between text-[11px] text-muted-foreground">
              <span>{time(first)}</span>
              <span>{time(first + span / 2)}</span>
              <span>{time(first + span)}</span>
            </div>
          </div>
        )}
      </CardContent>
    </Card>
  )
}

/** Which profile a day follows: by the day of the week, or by the colour announced. */
export function CalendarCard({
  tariff,
  onChange,
  dayStartText = t("Le jour du tarif commence à"),
}: {
  /** A tariff, or anything made of profiles of day and a calendar (a charging profile). */
  tariff: {
    profiles: { id: string; name: string; color: string | null }[]
    calendar: TariffCalendar
  }
  onChange: (c: TariffCalendar) => void
  dayStartText?: string
}) {
  const cal = tariff.calendar
  const byColor = Object.values(cal.colors).some(Boolean)
  const pick = (value: string, set: (v: string) => void, label: string) => (
    <Select value={value} onValueChange={set}>
      <SelectTrigger className="w-full" aria-label={label}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {tariff.profiles.map((p) => (
          <SelectItem key={p.id} value={p.id}>
            <span className="inline-flex items-center gap-2">
              <span
                className="size-2.5 rounded-full"
                style={{ background: p.color ?? PROFILE_COLORS[3] }}
              />
              {p.name}
            </span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Calendrier")}</CardTitle>
        <CardDescription>{t("Quel profil suit chaque jour")}</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-5">
        <div className="flex items-center justify-between gap-4">
          <div>
            <Label htmlFor="day-start">{dayStartText}</Label>
            <p className="text-sm text-muted-foreground">
              {t("06:00 pour Tempo : la nuit garde le profil de la veille.")}
            </p>
          </div>
          <Input
            id="day-start"
            type="time"
            step={1800}
            className="w-28"
            value={cal.day_start}
            onChange={(e) =>
              e.target.value && onChange({ ...cal, day_start: e.target.value })
            }
          />
        </div>
        <div className="grid gap-2">
          <Label>{t("Par jour de la semaine")}</Label>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-7">
            {DAY_LABEL.map((d, i) => (
              <div key={d} className="grid gap-1">
                <span className="text-xs text-muted-foreground">{d}</span>
                {pick(
                  cal.weekdays[i],
                  (v) =>
                    onChange({
                      ...cal,
                      weekdays: cal.weekdays.map((w, j) => (j === i ? v : w)),
                    }),
                  d
                )}
              </div>
            ))}
          </div>
        </div>
        <div className="grid gap-3">
          <div className="flex items-center justify-between gap-4">
            <div>
              <Label htmlFor="by-color">
                {t("Selon la couleur annoncée (Tempo)")}
              </Label>
              <p className="text-sm text-muted-foreground">
                {t(
                  "La couleur du jour l'emporte sur le jour de la semaine, dès qu'elle est connue."
                )}
              </p>
            </div>
            <Switch
              id="by-color"
              checked={byColor}
              onCheckedChange={(on) =>
                onChange({
                  ...cal,
                  colors: on
                    ? {
                        blue: tariff.profiles[0]?.id,
                        white: tariff.profiles[1]?.id ?? tariff.profiles[0]?.id,
                        red: tariff.profiles.at(-1)?.id,
                      }
                    : {},
                })
              }
            />
          </div>
          {byColor && (
            <div className="grid gap-2 sm:grid-cols-3">
              {COLORS.map(([key, label]) => (
                <Field key={key} label={t("Jour {color}", { color: label })}>
                  {pick(
                    cal.colors[key] ?? tariff.profiles[0].id,
                    (v) =>
                      onChange({ ...cal, colors: { ...cal.colors, [key]: v } }),
                    label
                  )}
                </Field>
              ))}
            </div>
          )}
        </div>
      </CardContent>
    </Card>
  )
}

/** A setting of an offer, as its module describes it (a region, a markup…). */
function OfferParam({
  field,
  value,
  onChange,
}: {
  field: TraitField
  value: unknown
  onChange: (v: unknown) => void
}) {
  const label = field.label[lang()] + (field.unit ? ` (${field.unit})` : "")
  const id = `offer-${field.name}`
  if (field.type === "enum")
    return (
      <Field label={label}>
        <Select
          value={typeof value === "string" ? value : undefined}
          onValueChange={onChange}
        >
          <SelectTrigger className="w-full" aria-label={label}>
            <SelectValue placeholder={t("Choisir")} />
          </SelectTrigger>
          <SelectContent>
            {(field.values ?? []).map((v) => (
              <SelectItem key={v} value={v}>
                {field.value_labels?.[v]?.[lang()] ?? v}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>
    )
  if (field.type === "bool")
    return (
      <Field label={label} htmlFor={id}>
        <Switch
          id={id}
          checked={value === true}
          onCheckedChange={(v) => onChange(v)}
        />
      </Field>
    )
  const numeric = field.type === "number" || field.type === "integer"
  return (
    <Field label={label} htmlFor={id}>
      <Input
        id={id}
        inputMode={numeric ? "decimal" : undefined}
        defaultValue={
          value === undefined || value === null ? "" : String(value)
        }
        placeholder={field.optional ? t("Facultatif") : undefined}
        onChange={(e) => {
          const text = e.target.value.trim()
          if (!numeric) return onChange(text || undefined)
          const n = Number(text.replace(",", "."))
          onChange(text === "" || !Number.isFinite(n) ? undefined : n)
        }}
      />
    </Field>
  )
}

/** Settings › Electricity: the contract of the home and its prices, dated. */
export function ElectricityTab() {
  const qc = useQueryClient()
  // The contract of the installation chosen: each place has its own.
  const installation = useChosenInstallation()
  const id = installation?.id ?? 0
  const view = useTariff()
  const price = usePrice()
  const offers = useOffers().data ?? []
  // What is being changed: the contract, and the tariff from `from` on (null: as saved).
  const [contract, setContract] = useState<Contract | null>(null)
  const [edit, setEdit] = useState<{ from: string; tariff: Tariff } | null>(
    null
  )
  const [newFrom, setNewFrom] = useState(today())
  const [allVersions, setAllVersions] = useState(false)

  const saved = view.data
  const versions = saved?.versions ?? []
  const latest = versions.at(-1)
  const shown =
    edit ?? (latest ? { from: latest.valid_from, tariff: latest.tariff } : null)
  const c: Contract = contract ??
    saved?.contract ?? {
      country: "FR",
      supplier: null,
      offer: "custom",
      power_kva: 9,
      currency: "EUR",
      offpeak: [],
    }
  // An offer of a module takes its prices: only the buy-back price is one's own (and the
  // subscription of an offer of daily prices).
  const byModule = c.offer !== "custom"
  const offer = offerOf(offers, c)
  const country = c.country ?? "FR"
  const available = offers.filter(
    (o) =>
      o.countries.includes(country) ||
      keyOf(o) === keyOf({ module: c.module, id: c.offer })
  )
  const ownSubscription = !byModule || !!offer?.dynamic
  const dirty = contract !== null || edit !== null
  // No offer stands out before a contract is set.
  const chosen =
    contract || saved?.contract
      ? byModule
        ? keyOf({ module: c.module, id: c.offer })
        : "custom"
      : null
  const missing = offer?.params.find(
    (f) => !f.optional && (c.params?.[f.name] ?? "") === ""
  )

  const done = (v: TariffView) => {
    qc.setQueryData(["tariff", id], v)
    qc.invalidateQueries({ queryKey: ["price", id] })
    qc.invalidateQueries({ queryKey: ["energy-days"] })
    qc.invalidateQueries({ queryKey: ["energy-day"] })
  }
  const save = useMutation({
    mutationFn: async () => {
      let v: TariffView | undefined
      if (edit && byModule && offer?.dynamic && latest) {
        // The days to come start from the last one.
        v = await api.saveTariff(id, latest.valid_from, {
          ...latest.tariff,
          subscription: edit.tariff.subscription,
          export_price: edit.tariff.export_price,
        })
      } else if (edit && byModule) {
        // The buy-back price, on every grid (the module's are read again with it).
        for (const x of versions)
          v = await api.saveTariff(id, x.valid_from, {
            ...x.tariff,
            export_price: edit.tariff.export_price,
          })
      } else if (edit) v = await api.saveTariff(id, edit.from, edit.tariff)
      if (contract) v = await api.saveContract(id, contract)
      return v
    },
    onSuccess: (v) => {
      if (v) done(v)
      setContract(null)
      setEdit(null)
      toast.success(t("Prix de l'électricité enregistrés"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const remove = useMutation({
    mutationFn: (from: string) => api.deleteTariff(id, from),
    onSuccess: (v) => {
      done(v)
      setEdit(null)
    },
    onError: (e) => toast.error(errorText(e)),
  })

  if (!installation)
    return (
      <p className="text-sm text-muted-foreground">
        {t(
          "Choisissez une installation : chacune a son contrat d'électricité."
        )}
      </p>
    )
  if (view.isLoading) return <Skeleton className="h-96 w-full rounded-3xl" />

  const setTariff = (tariff: Tariff) =>
    setEdit({ from: shown?.from ?? today(), tariff })
  const chooseOffer = (o: ElectricityOffer | null) => {
    if (!o) {
      // Prices of one's own, from today: those shown, to change.
      setContract({ ...c, offer: "custom", module: undefined, params: {} })
      setEdit({
        from: today(),
        tariff: latest ? structuredClone(latest.tariff) : template(),
      })
    } else {
      const same = keyOf(o) === keyOf({ module: c.module, id: c.offer })
      setContract({
        ...c,
        offer: o.id,
        module: o.module,
        supplier: o.supplier,
        params: same ? (c.params ?? {}) : {},
      })
      setEdit(null)
    }
  }
  const setParam = (name: string, value: unknown) =>
    setContract({ ...c, params: { ...(c.params ?? {}), [name]: value } })
  const tariff = shown?.tariff
  const wrong = byModule
    ? !offer
      ? t("Le module de cette offre est arrêté : choisissez-en une autre.")
      : offer.power && !c.power_kva
        ? t("Choisissez la puissance souscrite.")
        : missing
          ? t("Complétez les réglages de l'offre.")
          : null
    : tariff
      ? problem(tariff)
      : null
  const offpeak = c.offpeak.length
    ? c.offpeak
    : [{ from: "22:00", to: "06:00" }]
  const setOffpeak = (list: OffPeak[]) => setContract({ ...c, offpeak: list })

  return (
    <div className="grid gap-6">
      {price.data && <PriceNow price={price.data} tariff={latest?.tariff} />}

      <Card className="rounded-3xl">
        <CardHeader>
          <CardTitle>
            {t("Contrat de {name}", { name: installation.name })}
          </CardTitle>
          <CardDescription>
            {t(
              "Chaque installation a le sien : changez d'installation pour régler celui d'un autre lieu. Prix TTC, comme sur la facture."
            )}
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-5">
          <div className="grid gap-4 sm:grid-cols-3">
            <Field label={t("Pays")}>
              <Select
                value={c.country ?? "FR"}
                onValueChange={(country) =>
                  setContract({
                    ...c,
                    country,
                    currency: CURRENCY[country] ?? "EUR",
                  })
                }
              >
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {COUNTRIES.map(([code, name]) => (
                    <SelectItem key={code} value={code}>
                      {name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
            <Field label={t("Fournisseur")} htmlFor="supplier">
              <Input
                id="supplier"
                readOnly={byModule}
                value={c.supplier ?? ""}
                placeholder="EDF, TotalEnergies…"
                onChange={(e) =>
                  setContract({ ...c, supplier: e.target.value || null })
                }
              />
            </Field>
            <Field label={t("Puissance souscrite")}>
              <Select
                value={c.power_kva ? String(c.power_kva) : undefined}
                onValueChange={(v) =>
                  setContract({ ...c, power_kva: Number(v) })
                }
              >
                <SelectTrigger className="w-full">
                  <SelectValue placeholder={t("Choisir")} />
                </SelectTrigger>
                <SelectContent>
                  {POWERS.map((p) => (
                    <SelectItem key={p} value={String(p)}>
                      {p} kVA
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          </div>
          <div className="grid gap-2">
            <Label>{t("Offre")}</Label>
            <div className="flex flex-wrap gap-2">
              {available.map((o) => (
                <Button
                  key={keyOf(o)}
                  type="button"
                  variant={chosen === keyOf(o) ? "default" : "outline"}
                  aria-pressed={chosen === keyOf(o)}
                  onClick={() => chooseOffer(o)}
                >
                  {o.supplier} · {o.name[lang()]}
                </Button>
              ))}
              <Button
                type="button"
                variant={chosen === "custom" ? "default" : "outline"}
                aria-pressed={chosen === "custom"}
                onClick={() => chooseOffer(null)}
              >
                {t("Personnalisée")}
              </Button>
            </div>
            <p className="text-sm text-muted-foreground">
              {!byModule
                ? t(
                    "Des prix à vous, réglés ci-dessous. « Personnalisée » part des prix affichés."
                  )
                : offer?.dynamic
                  ? t(
                      "Le prix de chaque jour, publié la veille par {supplier} et relu chaque heure. L'abonnement et le rachat du surplus restent les vôtres.",
                      { supplier: offer.supplier }
                    )
                  : t(
                      "Les grilles publiées pour votre puissance, relues chaque semaine : une nouvelle grille s'ajoute à sa date."
                    )}
            </p>
            {available.length === 0 && (
              <p className="flex items-start gap-2 text-sm text-muted-foreground">
                <Info className="mt-0.5 size-4 shrink-0" aria-hidden />
                {t(
                  "Aucun module ne donne d'offre pour ce pays : réglez vos prix ci-dessous, ou ajoutez le module de votre fournisseur dans Réglages › Modules."
                )}
              </p>
            )}
          </div>
          {offer && offer.params.length > 0 && (
            <div className="grid gap-4 sm:grid-cols-3">
              {offer.params.map((f) => (
                <OfferParam
                  key={f.name}
                  field={f}
                  value={c.params?.[f.name]}
                  onChange={(v) => setParam(f.name, v)}
                />
              ))}
            </div>
          )}
          {offer?.offpeak && (
            <div className="grid gap-2">
              <Label>{t("Heures creuses")}</Label>
              <p className="text-sm text-muted-foreground">
                {t(
                  "Fixées par le gestionnaire du réseau pour chaque logement : elles sont sur votre facture."
                )}
              </p>
              {offpeak.map((o, i) => (
                <div key={i} className="flex flex-wrap items-center gap-2">
                  <Input
                    type="time"
                    step={1800}
                    className="w-28"
                    aria-label={t("Début")}
                    value={o.from}
                    onChange={(e) =>
                      e.target.value &&
                      setOffpeak(
                        offpeak.map((x, j) =>
                          j === i ? { ...x, from: e.target.value } : x
                        )
                      )
                    }
                  />
                  <span className="text-muted-foreground">→</span>
                  <Input
                    type="time"
                    step={1800}
                    className="w-28"
                    aria-label={t("Fin")}
                    value={o.to}
                    onChange={(e) =>
                      e.target.value &&
                      setOffpeak(
                        offpeak.map((x, j) =>
                          j === i ? { ...x, to: e.target.value } : x
                        )
                      )
                    }
                  />
                  {offpeak.length > 1 && (
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={t("Retirer cette plage")}
                      onClick={() =>
                        setOffpeak(offpeak.filter((_, j) => j !== i))
                      }
                    >
                      <Trash2 />
                    </Button>
                  )}
                </div>
              ))}
              {offpeak.length < 3 && (
                <Button
                  variant="outline"
                  size="sm"
                  className="justify-self-start"
                  onClick={() =>
                    setOffpeak([...offpeak, { from: "12:00", to: "14:00" }])
                  }
                >
                  <Plus /> {t("Ajouter une plage")}
                </Button>
              )}
            </div>
          )}
        </CardContent>
      </Card>

      {!tariff ? (
        <Card className="rounded-3xl">
          <CardContent className="grid justify-items-start gap-3">
            <p className="text-muted-foreground">
              {t(
                "Aucun prix pour l'instant. Choisissez votre offre ci-dessus pour partir de sa grille, ou une grille personnalisée."
              )}
            </p>
          </CardContent>
        </Card>
      ) : (
        <>
          <Card className="rounded-3xl">
            <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
              <div>
                <CardTitle>{t("Prix")}</CardTitle>
                <CardDescription>
                  {t("À partir du {day}", { day: dayText(shown!.from) })}
                  {edit &&
                    !versions.some((v) => v.valid_from === edit.from) && (
                      <Badge variant="secondary" className="ml-2">
                        {t("nouveaux prix")}
                      </Badge>
                    )}
                </CardDescription>
              </div>
            </CardHeader>
            <CardContent className="grid gap-5">
              <div className="grid gap-4 sm:grid-cols-2">
                <Field
                  label={t("Abonnement ({currency} par mois)", {
                    currency: c.currency,
                  })}
                  htmlFor="subscription"
                >
                  {!ownSubscription ? (
                    <Input
                      id="subscription"
                      readOnly
                      value={money(tariff.subscription, c.currency, 2)}
                    />
                  ) : (
                    <PriceInput
                      id="subscription"
                      value={tariff.subscription}
                      onChange={(v) =>
                        v !== null && setTariff({ ...tariff, subscription: v })
                      }
                    />
                  )}
                </Field>
                <Field
                  label={t("Rachat du surplus ({currency} / kWh, facultatif)", {
                    currency: c.currency,
                  })}
                  htmlFor="export"
                >
                  <PriceInput
                    id="export"
                    value={tariff.export_price}
                    onChange={(v) => setTariff({ ...tariff, export_price: v })}
                  />
                </Field>
              </div>
              <div className="grid gap-3">
                <div className="flex items-center justify-between gap-3">
                  <Label>{t("Profils de jour")}</Label>
                  {!byModule && (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={tariff.profiles.length >= 10}
                      onClick={() => {
                        const base = tariff.profiles[0]
                        const p: DayProfile = {
                          ...base,
                          id: newProfileId(tariff.profiles),
                          name: t("Nouveau profil"),
                          color:
                            PROFILE_COLORS[
                              tariff.profiles.length % PROFILE_COLORS.length
                            ],
                        }
                        setTariff({
                          ...tariff,
                          profiles: [...tariff.profiles, p],
                        })
                      }}
                    >
                      <Plus /> {t("Ajouter un profil")}
                    </Button>
                  )}
                </div>
                {tariff.profiles.map((p, i) => (
                  <ProfileEditor
                    key={p.id}
                    profile={p}
                    readOnly={byModule}
                    currency={c.currency}
                    onChange={(next) =>
                      setTariff({
                        ...tariff,
                        profiles: tariff.profiles.map((x, j) =>
                          j === i ? next : x
                        ),
                      })
                    }
                    onRemove={
                      tariff.profiles.length > 1
                        ? () => {
                            const rest = tariff.profiles.filter(
                              (_, j) => j !== i
                            )
                            const fallback = rest[0].id
                            const cal = tariff.calendar
                            const swap = (id?: string) =>
                              id === p.id ? fallback : id
                            setTariff({
                              ...tariff,
                              profiles: rest,
                              calendar: {
                                ...cal,
                                weekdays: cal.weekdays.map((w) => swap(w)!),
                                colors: Object.fromEntries(
                                  Object.entries(cal.colors).map(([k, v]) => [
                                    k,
                                    swap(v),
                                  ])
                                ),
                              },
                            })
                          }
                        : undefined
                    }
                  />
                ))}
              </div>
            </CardContent>
          </Card>

          {!byModule && (
            <CalendarCard
              tariff={tariff}
              onChange={(calendar) => setTariff({ ...tariff, calendar })}
            />
          )}
        </>
      )}

      {dirty && (
        <div className="sticky bottom-4 z-10 flex flex-wrap items-center justify-end gap-3 rounded-2xl border bg-card/95 p-3 shadow-lg backdrop-blur">
          {wrong && (
            <span className="mr-auto text-sm text-destructive">{wrong}</span>
          )}
          <Button
            variant="ghost"
            onClick={() => {
              setContract(null)
              setEdit(null)
            }}
          >
            <Undo2 /> {t("Annuler")}
          </Button>
          <Button
            disabled={save.isPending || !!wrong}
            onClick={() => save.mutate()}
          >
            <Save />{" "}
            {save.isPending && byModule && contract
              ? t("Lecture des prix de l'offre…")
              : t("Enregistrer")}
          </Button>
        </div>
      )}

      <Card className="rounded-3xl">
        <CardHeader>
          <CardTitle>{t("Historique des prix")}</CardTitle>
          <CardDescription>
            {t(
              "Chaque changement de prix commence un jour : les coûts passés gardent leurs prix."
            )}
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-4">
          {versions.length > 0 && (
            <ul className="grid">
              {[...versions]
                .reverse()
                .slice(0, allVersions ? undefined : 5)
                .map((v, i) => {
                  const next = versions[versions.length - i]?.valid_from
                  const until = next && shiftDay(next, -1)
                  const current = shown?.from === v.valid_from
                  return (
                    <li
                      key={v.valid_from}
                      className="flex flex-wrap items-center gap-3 border-b py-2.5 last:border-b-0"
                    >
                      <History
                        className="size-4 text-muted-foreground"
                        aria-hidden
                      />
                      <div className="min-w-0 flex-1">
                        <div className="font-medium">
                          {until
                            ? t("Du {from} au {until}", {
                                from: dayText(v.valid_from),
                                until: dayText(until),
                              })
                            : t("Depuis le {from}", {
                                from: dayText(v.valid_from),
                              })}
                        </div>
                        <div className="text-sm text-muted-foreground">
                          {v.tariff.profiles.map((p) => p.name).join(", ")} ·{" "}
                          {t("abonnement {price} par mois", {
                            price: money(v.tariff.subscription, c.currency, 2),
                          })}
                        </div>
                      </div>
                      {i === 0 && (
                        <Badge variant="secondary">{t("en cours")}</Badge>
                      )}
                      {!byModule && (
                        <Button
                          variant={current ? "secondary" : "outline"}
                          size="sm"
                          disabled={current}
                          onClick={() =>
                            setEdit({ from: v.valid_from, tariff: v.tariff })
                          }
                        >
                          {current ? t("Affichés") : t("Voir et modifier")}
                        </Button>
                      )}
                      {!byModule && (
                        <Confirm
                          title={t("Supprimer ces prix ?")}
                          description={t(
                            "Les jours qu'ils couvraient prendront les prix d'avant."
                          )}
                          onConfirm={() => remove.mutate(v.valid_from)}
                        >
                          <Button
                            variant="ghost"
                            size="icon"
                            aria-label={t("Supprimer ces prix")}
                          >
                            <Trash2 />
                          </Button>
                        </Confirm>
                      )}
                    </li>
                  )
                })}
            </ul>
          )}
          {versions.length > 5 && (
            <Button
              variant="ghost"
              size="sm"
              className="justify-self-start"
              onClick={() => setAllVersions(!allVersions)}
            >
              {allVersions
                ? t("Afficher les plus récents")
                : t("Tout afficher ({n})", { n: versions.length })}
            </Button>
          )}
          {tariff && !byModule && (
            <div className="flex flex-wrap items-end gap-3">
              <Field label={t("Nouveaux prix à partir du")} htmlFor="new-from">
                <Input
                  id="new-from"
                  type="date"
                  className="w-44"
                  value={newFrom}
                  onChange={(e) => setNewFrom(e.target.value)}
                />
              </Field>
              <Button
                variant="outline"
                disabled={!newFrom}
                onClick={() =>
                  setEdit({ from: newFrom, tariff: structuredClone(tariff) })
                }
              >
                <CalendarPlus /> {t("Partir des prix affichés")}
              </Button>
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  )
}
