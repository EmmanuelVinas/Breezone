import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ChevronDown,
  ChevronRight,
  ChevronUp,
  Film,
  Folder,
  Loader2,
  Music,
  Pause,
  Pencil,
  Play,
  Plus,
  RotateCcw,
  SkipBack,
  SkipForward,
  Square,
  Trash2,
  X,
} from "lucide-react"
import { toast } from "sonner"
import type { DeviceView } from "@/lib/api"
import { api } from "@/lib/api"
import { LIGHT_COLORS, LIGHT_EFFECTS, LIGHT_SPEEDS } from "@/lib/ambiance-looks"
import { errorText } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { isVideo } from "@/lib/web-player"
import { cn } from "@/lib/utils"
import { Confirm } from "@/components/confirm"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"

/* The scenarios of the table of ambience: steps played one after the other on the decks (where,
 * what, the lights, the crossfade, when the next comes). The table plays them itself, page closed;
 * this bar starts them, shows the one playing and edits them. */

type Song = { url: string; title: string }

/** A video in a list of titles. */
export function VideoBadge() {
  return (
    <span className="shrink-0 rounded-sm bg-muted px-1 py-px text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
      {t("Vidéo")}
    </span>
  )
}
export type ScenarioStep = {
  deck: "a" | "b" | "both"
  favorite?: string | null
  songs: Song[]
  color: string
  effect: string
  speed: string
  fade_s: number
  /** Where the crossfader stops, 0 (A) … 100 (B); none: all to the step's deck. */
  crossfader?: number | null
  next: "manual" | "after" | "end" | "at"
  after_s: number
  /** Where its track starts (s), on a downbeat. */
  start_s?: number
  /** `at`: the point of its track where the next step comes in (s). */
  at_s?: number
  /** The speed of its track (%). */
  rate?: number
  /** The volume of its decks (%), to even out tracks louder or softer than the others. */
  volume?: number
  /** Other colours, mixed over the lights with the first (up to three). */
  colors?: string[]
}
export type Scenario = { name: string; steps: ScenarioStep[] }

type State = Record<string, unknown>
const stateOf = (d: DeviceView | undefined): State => (d?.state ?? {}) as State
const words = (v: unknown) =>
  Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []

/** The scenarios a table keeps (none from a table that predates them). */
export function scenariosOf(table: DeviceView | undefined): Scenario[] | null {
  const book = stateOf(table).scenario_book
  if (typeof book !== "string") return null
  try {
    const list: unknown = JSON.parse(book)
    return Array.isArray(list) ? (list as Scenario[]) : []
  } catch {
    return []
  }
}

const DECK_COLOR = { a: "var(--color-primary)", b: "var(--color-warning)" }
const deckLetter = (d: ScenarioStep["deck"]) =>
  d === "a" ? "A" : d === "b" ? "B" : "A+B"
const deckCrossfader = (d: ScenarioStep["deck"]) =>
  d === "a" ? 0 : d === "b" ? 100 : 50

function clock(s: number) {
  const v = Math.max(0, Math.round(s))
  return `${Math.floor(v / 60)}:${String(v % 60).padStart(2, "0")}`
}

function DeckBadge({ deck }: { deck: ScenarioStep["deck"] }) {
  return (
    <span
      className="rounded-md px-1.5 py-0.5 text-[10px] font-extrabold text-background"
      style={{
        background:
          deck === "both"
            ? `linear-gradient(90deg, ${DECK_COLOR.a}, ${DECK_COLOR.b})`
            : DECK_COLOR[deck],
      }}
    >
      {deckLetter(deck)}
    </span>
  )
}

/** What a step plays, in a few words. */
function playsOf(s: ScenarioStep) {
  if (s.favorite) return s.favorite
  if (s.songs.length === 1) return s.songs[0].title
  return tn(s.songs.length, "{n} titre", "{n} titres")
}

function nextOf(s: ScenarioStep) {
  return s.next === "after"
    ? t("suite après {time}", { time: clock(s.after_s) })
    : s.next === "end"
      ? t("suite à la fin du titre")
      : s.next === "at"
        ? t("suite à {time} du titre", { time: clock(s.at_s ?? 0) })
        : t("suite à la main")
}

/** Under the console, while a scenario plays: its steps, what plays, previous, next, stop. */
export function ScenarioBar({ table }: { table: DeviceView | undefined }) {
  const qc = useQueryClient()
  const act = useMutation({
    mutationFn: (p: { action: string; params?: Record<string, unknown> }) =>
      api.act(table!.id, "audio.mixer", p.action, p.params ?? {}),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const list = scenariosOf(table)
  if (!table || list === null) return null
  const s = stateOf(table)
  const usable = table.can_control && table.available
  const playing = list.find((x) => x.name === s.scenario)
  const at = typeof s.scenario_step === "number" ? s.scenario_step - 1 : 0
  const nextIn =
    typeof s.scenario_next_in === "number" ? s.scenario_next_in : null
  const current = playing?.steps[at]
  const paused = s.scenario_paused === true
  if (!playing || !current) return null
  return (
    <section
      className="mt-3.5 flex flex-wrap items-center gap-3 rounded-[22px] border border-warning/45 bg-card p-3"
      aria-label={t("Scénarios")}
    >
      <div className="min-w-0">
        <div className="text-xs font-bold tracking-wider text-muted-foreground uppercase">
          {t("Scénario · étape {n}/{total}", {
            n: at + 1,
            total: playing.steps.length,
          })}
        </div>
        <div className="truncate font-semibold">{playing.name}</div>
      </div>
      <div className="flex items-center gap-1.5">
        {playing.steps.map((st, i) => (
          <button
            key={i}
            type="button"
            disabled={!usable}
            onClick={() =>
              act.mutate({
                action: "run_scenario",
                params: { scenario: playing.name, step: i + 1 },
              })
            }
            title={`${i + 1} · ${playsOf(st)}`}
            className={cn(
              "flex items-center gap-1.5 rounded-lg border px-2 py-1 text-xs",
              i < at && "opacity-50",
              i === at && "border-foreground/50 bg-muted font-semibold"
            )}
          >
            {i + 1} <DeckBadge deck={st.deck} />
          </button>
        ))}
      </div>
      <div className="min-w-0 flex-1 text-sm">
        <span
          className="mr-1.5 inline-block size-2.5 rounded-full align-middle"
          style={{ background: current.color }}
        />
        <span className="truncate">{playsOf(current)}</span>
        <span className="text-muted-foreground">
          {" · "}
          {paused
            ? t("en pause")
            : nextIn !== null
              ? t("suite dans {time}", { time: clock(nextIn) })
              : nextOf(current)}
        </span>
      </div>
      <div className="flex gap-1.5">
        <Button
          size="icon"
          variant="outline"
          disabled={!usable}
          aria-label={t("Recommencer le scénario")}
          title={t("Recommencer le scénario")}
          onClick={() =>
            act.mutate({
              action: "run_scenario",
              params: { scenario: playing.name, step: 1 },
            })
          }
        >
          <RotateCcw />
        </Button>
        <Button
          size="icon"
          variant="outline"
          disabled={!usable}
          aria-label={t("Étape précédente")}
          onClick={() => act.mutate({ action: "scenario_previous" })}
        >
          <SkipBack />
        </Button>
        <Button
          size="icon"
          variant="outline"
          disabled={!usable}
          aria-label={t("Étape suivante")}
          onClick={() => act.mutate({ action: "scenario_next" })}
        >
          <SkipForward />
        </Button>
        <Button
          size="icon"
          variant={paused ? "default" : "outline"}
          disabled={!usable}
          aria-label={
            paused
              ? t("Reprendre le scénario")
              : t("Mettre le scénario en pause")
          }
          onClick={() =>
            act.mutate({
              action: paused ? "resume_scenario" : "pause_scenario",
            })
          }
        >
          {paused ? <Play /> : <Pause />}
        </Button>
        <Button
          size="icon"
          variant="outline"
          disabled={!usable}
          aria-label={t("Arrêter le scénario")}
          onClick={() => act.mutate({ action: "stop_scenario" })}
        >
          <Square />
        </Button>
      </div>
    </section>
  )
}

/** The scenarios kept (a tab of the library): run one, change one, make one. */
export function ScenarioList({
  module,
  table,
  decks,
  search,
}: {
  module: string
  table: DeviceView | undefined
  decks: (DeviceView | undefined)[]
  search: string
}) {
  const [editing, setEditing] = useState<{
    scenario?: Scenario
    nonce: number
  } | null>(null)
  const qc = useQueryClient()
  const act = useMutation({
    mutationFn: (p: { action: string; params?: Record<string, unknown> }) =>
      api.act(table!.id, "audio.mixer", p.action, p.params ?? {}),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const list = scenariosOf(table)
  if (!table || list === null) return null
  const usable = table.can_control && table.available
  const all = list
  const shown = all.filter((x) =>
    x.name.toLowerCase().includes(search.trim().toLowerCase())
  )
  return (
    <div className="mt-3 flex flex-wrap items-center gap-3">
      {shown.map((x) => (
        <div
          key={x.name}
          className="flex items-center gap-2 rounded-2xl border bg-muted/40 py-1.5 pr-1.5 pl-1.5"
        >
          <Button
            size="icon"
            className="size-8 rounded-xl"
            disabled={!usable || act.isPending}
            aria-label={t("Lancer « {name} »", { name: x.name })}
            onClick={() =>
              act.mutate({
                action: "run_scenario",
                params: { scenario: x.name },
              })
            }
          >
            <Play />
          </Button>
          <span className="min-w-0">
            <b className="block truncate text-sm">{x.name}</b>
            <span className="text-xs text-muted-foreground">
              {tn(x.steps.length, "{n} étape", "{n} étapes")}
            </span>
          </span>
          <Button
            size="icon"
            variant="ghost"
            className="size-8"
            disabled={!usable}
            aria-label={t("Modifier « {name} »", { name: x.name })}
            onClick={() => setEditing({ scenario: x, nonce: Date.now() })}
          >
            <Pencil />
          </Button>
        </div>
      ))}
      {!all.length && (
        <span className="text-sm text-muted-foreground">
          {t(
            "Enchaînez musiques, platines et lumières, et lancez le tout d'un geste ou d'un pad."
          )}
        </span>
      )}
      <Button
        variant="outline"
        size="sm"
        disabled={!usable}
        className="ml-auto"
        onClick={() => setEditing({ nonce: Date.now() })}
      >
        <Plus /> {t("Nouveau scénario")}
      </Button>
      {editing && (
        <ScenarioEditor
          key={editing.nonce}
          module={module}
          table={table}
          decks={decks}
          scenario={editing.scenario}
          taken={all.map((x) => x.name)}
          onClose={() => setEditing(null)}
        />
      )}
    </div>
  )
}

const blankStep = (deck: ScenarioStep["deck"] = "a"): ScenarioStep => ({
  deck,
  favorite: null,
  songs: [],
  color: LIGHT_COLORS[0],
  effect: "fixed",
  speed: "medium",
  fade_s: 8,
  next: "end",
  after_s: 180,
})

/** A scenario's steps, one open at a time, in the order they play. */
function ScenarioEditor({
  module,
  table,
  decks,
  scenario,
  taken,
  onClose,
}: {
  module: string
  table: DeviceView
  decks: (DeviceView | undefined)[]
  scenario?: Scenario
  taken: string[]
  onClose: () => void
}) {
  const qc = useQueryClient()
  const [name, setName] = useState(scenario?.name ?? "")
  const [steps, setSteps] = useState<ScenarioStep[]>(
    () =>
      scenario?.steps.map((s) => ({ ...s, songs: [...s.songs] })) ?? [
        blankStep(),
      ]
  )
  const [open, setOpen] = useState(0)
  const favorites = [
    ...new Set(decks.flatMap((d) => words(stateOf(d).favorites))),
  ]
  const set = (i: number, patch: Partial<ScenarioStep>) =>
    setSteps((list) => list.map((s, k) => (k === i ? { ...s, ...patch } : s)))
  const move = (i: number, by: number) =>
    setSteps((list) => {
      const to = i + by
      if (to < 0 || to >= list.length) return list
      const next = [...list]
      ;[next[i], next[to]] = [next[to], next[i]]
      setOpen(to)
      return next
    })
  const done = () => {
    qc.invalidateQueries({ queryKey: ["devices"] })
    onClose()
  }
  const save = useMutation({
    mutationFn: () =>
      api.act(table.id, "audio.mixer", "save_scenario", {
        definition: JSON.stringify({ name: name.trim(), steps }),
        ...(scenario ? { previous: scenario.name } : {}),
      }),
    onSuccess: () => {
      toast.success(t("Scénario enregistré"))
      done()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const remove = useMutation({
    mutationFn: () =>
      api.act(table.id, "audio.mixer", "delete_scenario", {
        scenario: scenario!.name,
      }),
    onSuccess: done,
    onError: (e) => toast.error(errorText(e)),
  })
  const clash = name.trim() !== scenario?.name && taken.includes(name.trim())
  const empty = steps.some((s) => !s.favorite && !s.songs.length)

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>
            {scenario ? t("Modifier le scénario") : t("Nouveau scénario")}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Chaque étape dit où et quoi jouer, avec quelles lumières, le fondu depuis l'étape d'avant et quand passer à la suite. Breezone le joue tout seul, page fermée."
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-3">
          <div className="grid gap-2">
            <Label htmlFor="scenario-name">{t("Nom")}</Label>
            <Input
              id="scenario-name"
              value={name}
              maxLength={60}
              placeholder={t("Soirée basque")}
              onChange={(e) => setName(e.target.value)}
            />
            {clash && (
              <p className="text-xs text-destructive">
                {t("Un autre scénario porte déjà ce nom.")}
              </p>
            )}
          </div>
          <ol className="grid gap-2">
            {steps.map((s, i) => (
              <li key={i} className="rounded-2xl border">
                <div className="flex items-center gap-2 p-2.5">
                  <button
                    type="button"
                    onClick={() => setOpen(i)}
                    className="flex min-w-0 flex-1 items-center gap-2 text-left text-sm"
                  >
                    <span className="w-5 text-center font-bold text-muted-foreground">
                      {i + 1}
                    </span>
                    <DeckBadge deck={s.deck} />
                    <span
                      className="size-3 shrink-0 rounded-full"
                      style={{ background: s.color }}
                    />
                    <span className="truncate">
                      {s.favorite || s.songs.length
                        ? playsOf(s)
                        : t("Rien à jouer")}
                    </span>
                    <span className="hidden truncate text-xs text-muted-foreground sm:inline">
                      · {nextOf(s)}
                    </span>
                  </button>
                  <Button
                    size="icon"
                    variant="ghost"
                    className="size-7"
                    aria-label={t("Monter")}
                    disabled={i === 0}
                    onClick={() => move(i, -1)}
                  >
                    <ChevronUp />
                  </Button>
                  <Button
                    size="icon"
                    variant="ghost"
                    className="size-7"
                    aria-label={t("Descendre")}
                    disabled={i === steps.length - 1}
                    onClick={() => move(i, 1)}
                  >
                    <ChevronDown />
                  </Button>
                  <Button
                    size="icon"
                    variant="ghost"
                    className="size-7 text-destructive"
                    aria-label={t("Retirer l'étape")}
                    disabled={steps.length === 1}
                    onClick={() => {
                      setSteps((list) => list.filter((_, k) => k !== i))
                      setOpen(0)
                    }}
                  >
                    <X />
                  </Button>
                </div>
                {open === i && (
                  <StepEditor
                    module={module}
                    step={s}
                    first={i === 0}
                    favorites={favorites}
                    onChange={(patch) => set(i, patch)}
                  />
                )}
              </li>
            ))}
          </ol>
          <Button
            variant="outline"
            className="w-fit"
            disabled={steps.length >= 20}
            onClick={() => {
              setSteps((list) => [
                ...list,
                blankStep(list[list.length - 1]?.deck === "a" ? "b" : "a"),
              ])
              setOpen(steps.length)
            }}
          >
            <Plus /> {t("Ajouter une étape")}
          </Button>
        </div>
        <DialogFooter className="sm:justify-between">
          {scenario ? (
            <Confirm
              title={t("Supprimer « {name} » ?", { name: scenario.name })}
              description={t(
                "Les pads et automatisations qui le lancent ne feront plus rien."
              )}
              onConfirm={() => remove.mutate()}
            >
              <Button variant="ghost" className="text-destructive">
                <Trash2 /> {t("Supprimer")}
              </Button>
            </Confirm>
          ) : (
            <span />
          )}
          <div className="flex gap-2">
            <Button variant="ghost" onClick={onClose}>
              {t("Annuler")}
            </Button>
            <Button
              disabled={save.isPending || !name.trim() || clash || empty}
              onClick={() => save.mutate()}
            >
              {save.isPending && <Loader2 className="animate-spin" />}
              {t("Enregistrer")}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function Seg<T extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: T
  options: { id: T; label: string }[]
  onChange: (v: T) => void
  label: string
}) {
  return (
    <div
      className="inline-flex w-fit rounded-lg border p-0.5 text-xs"
      role="group"
      aria-label={label}
    >
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          aria-pressed={value === o.id}
          onClick={() => onChange(o.id)}
          className={cn(
            "rounded-md px-2.5 py-1",
            value === o.id ? "bg-muted font-semibold" : "text-muted-foreground"
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  )
}

/** One step: where, what, the lights, the crossfade to it, when the next comes. */
function StepEditor({
  module,
  step,
  first,
  favorites,
  onChange,
}: {
  module: string
  step: ScenarioStep
  first: boolean
  favorites: string[]
  onChange: (patch: Partial<ScenarioStep>) => void
}) {
  const [source, setSource] = useState<"favorite" | "songs">(
    step.songs.length || !favorites.length ? "songs" : "favorite"
  )
  const fader = step.crossfader ?? deckCrossfader(step.deck)
  return (
    <div className="grid gap-3 border-t p-3 text-sm">
      <div className="flex flex-wrap items-center gap-3">
        <Seg
          label={t("Platine")}
          value={step.deck}
          onChange={(deck) => onChange({ deck })}
          options={[
            { id: "a", label: t("Platine A") },
            { id: "b", label: t("Platine B") },
            { id: "both", label: t("A + B · même musique") },
          ]}
        />
      </div>
      <div className="grid gap-2">
        <Seg
          label={t("Musique")}
          value={source}
          onChange={(v) => {
            setSource(v)
            onChange(v === "favorite" ? { songs: [] } : { favorite: null })
          }}
          options={[
            { id: "songs", label: t("Albums") },
            { id: "favorite", label: t("Favori") },
          ]}
        />
        {source === "favorite" ? (
          <Select
            value={step.favorite ?? ""}
            onValueChange={(favorite) => onChange({ favorite })}
          >
            <SelectTrigger className="w-72" aria-label={t("Favori")}>
              <SelectValue placeholder={t("Choisir un favori")} />
            </SelectTrigger>
            <SelectContent>
              {favorites.map((f) => (
                <SelectItem key={f} value={f}>
                  {f}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        ) : (
          <SongPicker
            module={module}
            songs={step.songs}
            onChange={(songs) => onChange({ songs })}
          />
        )}
      </div>
      <div className="grid gap-2">
        <Label>{t("Lumières de la platine")}</Label>
        <div className="flex flex-wrap items-center gap-1.5">
          {LIGHT_COLORS.map((c) => (
            <button
              key={c}
              type="button"
              aria-label={c}
              aria-pressed={step.color === c}
              onClick={() =>
                onChange({
                  color: c,
                  colors: (step.colors ?? []).filter((x) => x !== c),
                })
              }
              className={cn(
                "size-6 rounded-full border border-white/15",
                step.color === c &&
                  "ring-2 ring-foreground ring-offset-1 ring-offset-background"
              )}
              style={{ background: c }}
            />
          ))}
          <span className="mx-1 h-5 w-px bg-border" />
          {LIGHT_EFFECTS.map(({ id, label, Icon }) => (
            <button
              key={id}
              type="button"
              aria-label={label}
              title={label}
              aria-pressed={step.effect === id}
              onClick={() => onChange({ effect: id })}
              className={cn(
                "grid size-8 place-items-center rounded-lg border",
                step.effect === id && "bg-muted text-foreground"
              )}
            >
              <Icon className="size-4" />
            </button>
          ))}
          {step.effect !== "fixed" && (
            <Seg
              label={t("Vitesse")}
              value={step.speed}
              onChange={(speed) => onChange({ speed })}
              options={LIGHT_SPEEDS.map((x) => ({
                id: x.id as string,
                label: x.label,
              }))}
            />
          )}
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="mr-1 text-xs text-muted-foreground">
            {t("Mêlée avec")}
          </span>
          {LIGHT_COLORS.filter((c) => c !== step.color).map((c) => {
            const on = (step.colors ?? []).includes(c)
            const full = (step.colors ?? []).length >= 3
            return (
              <button
                key={c}
                type="button"
                aria-label={c}
                aria-pressed={on}
                disabled={!on && full}
                onClick={() =>
                  onChange({
                    colors: on
                      ? (step.colors ?? []).filter((x) => x !== c)
                      : [...(step.colors ?? []), c],
                  })
                }
                className={cn(
                  "size-5 rounded-full border border-white/15 disabled:opacity-30",
                  on &&
                    "ring-2 ring-foreground ring-offset-1 ring-offset-background"
                )}
                style={{ background: c }}
              />
            )
          })}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
        <label className="flex items-center gap-2">
          <span className="text-muted-foreground">
            {first ? t("Fondu au départ") : t("Fondu depuis l'étape d'avant")}
          </span>
          <input
            type="range"
            min={0}
            max={60}
            value={step.fade_s}
            onChange={(e) => onChange({ fade_s: Number(e.target.value) })}
          />
          <span className="w-8 tabular-nums">{step.fade_s} s</span>
        </label>
        <label className="flex items-center gap-2">
          <span className="text-muted-foreground">{t("Crossfader")}</span>
          <span className="text-xs font-bold">A</span>
          <input
            type="range"
            min={0}
            max={100}
            step={5}
            value={fader}
            onChange={(e) => {
              const v = Number(e.target.value)
              onChange({
                crossfader: v === deckCrossfader(step.deck) ? null : v,
              })
            }}
          />
          <span className="text-xs font-bold">B</span>
        </label>
        <span className="text-xs text-muted-foreground">
          {fader === 50 && step.deck !== "both"
            ? t("Les deux platines à plein volume")
            : step.crossfader == null
              ? t("Tout le son sur la platine de l'étape")
              : null}
        </span>
        {step.crossfader != null && (
          <Button
            size="sm"
            variant="ghost"
            className="h-7"
            onClick={() => onChange({ crossfader: null })}
          >
            {t("Par défaut")}
          </Button>
        )}
      </div>
      {!step.favorite && (
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-muted-foreground">{t("Départ à")}</span>
          <Input
            type="number"
            min={0}
            step={0.1}
            className="h-8 w-20"
            aria-label={t("Départ dans le titre (s)")}
            value={step.start_s ?? 0}
            onChange={(e) =>
              onChange({ start_s: Math.max(0, Number(e.target.value)) })
            }
          />
          s<span className="ml-2 text-muted-foreground">{t("Vitesse")}</span>
          <Input
            type="number"
            min={25}
            max={300}
            className="h-8 w-20"
            aria-label={t("Vitesse du titre (%)")}
            value={step.rate ?? 100}
            onChange={(e) =>
              onChange({
                rate: Math.min(300, Math.max(25, Number(e.target.value))),
              })
            }
          />
          %
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-muted-foreground">{t("Volume")}</span>
        <Input
          type="number"
          min={0}
          max={100}
          className="h-8 w-20"
          aria-label={t("Volume des platines pendant l'étape (%)")}
          placeholder={t("Inchangé")}
          value={step.volume ?? ""}
          onChange={(e) =>
            onChange({
              volume:
                e.target.value === ""
                  ? undefined
                  : Math.min(100, Math.max(0, Number(e.target.value))),
            })
          }
        />
        %
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-muted-foreground">{t("Puis")}</span>
        <Seg
          label={t("Passer à la suite")}
          value={step.next}
          onChange={(next) =>
            onChange(
              next === "at" && !step.at_s
                ? { next, at_s: (step.start_s ?? 0) + 60 }
                : { next }
            )
          }
          options={[
            { id: "end", label: t("À la fin du titre") },
            { id: "at", label: t("À un point du titre") },
            { id: "after", label: t("Après une durée") },
            { id: "manual", label: t("À la main") },
          ]}
        />
        {step.next === "at" && (
          <span className="flex items-center gap-1">
            <Input
              type="number"
              min={0}
              step={0.1}
              className="h-8 w-20"
              aria-label={t("Point du titre (s)")}
              value={step.at_s ?? 0}
              onChange={(e) =>
                onChange({ at_s: Math.max(0, Number(e.target.value)) })
              }
            />
            s
          </span>
        )}
        {step.next === "after" && (
          <span className="flex items-center gap-1">
            <Input
              type="number"
              min={0}
              max={180}
              className="h-8 w-16"
              aria-label={t("Minutes")}
              value={Math.floor(step.after_s / 60)}
              onChange={(e) =>
                onChange({
                  after_s: Math.max(
                    5,
                    Number(e.target.value) * 60 + (step.after_s % 60)
                  ),
                })
              }
            />
            min
            <Input
              type="number"
              min={0}
              max={59}
              className="h-8 w-16"
              aria-label={t("Secondes")}
              value={step.after_s % 60}
              onChange={(e) =>
                onChange({
                  after_s: Math.max(
                    5,
                    Math.floor(step.after_s / 60) * 60 +
                      Math.min(59, Number(e.target.value))
                  ),
                })
              }
            />
            s
          </span>
        )}
      </div>
    </div>
  )
}

/** Songs of the albums' folder: a whole album, or titles one by one, in the order chosen. */
function SongPicker({
  module,
  songs,
  onChange,
}: {
  module: string
  songs: Song[]
  onChange: (songs: Song[]) => void
}) {
  const [path, setPath] = useState("")
  const folder = useQuery({
    queryKey: ["media-folder", module, path],
    queryFn: () => api.mediaFolder(module, path),
  })
  const playable = (folder.data?.tracks ?? []).map((s) => ({
    url: s.url,
    title: s.title,
  }))
  const crumbs = path ? path.split("/") : []
  return (
    <div className="grid gap-2">
      {songs.length > 0 && (
        <ol className="grid gap-1 rounded-xl bg-muted/40 p-2">
          {songs.map((s, i) => (
            <li
              key={`${i}-${s.url}`}
              className="flex items-center gap-2 text-sm"
            >
              {isVideo(s.url) ? (
                <Film className="size-3.5 shrink-0 text-muted-foreground" />
              ) : (
                <Music className="size-3.5 shrink-0 text-muted-foreground" />
              )}
              <span className="min-w-0 flex-1 truncate">{s.title}</span>
              {isVideo(s.url) && <VideoBadge />}
              <button
                type="button"
                aria-label={t("Retirer « {title} »", { title: s.title })}
                onClick={() => onChange(songs.filter((_, k) => k !== i))}
                className="text-muted-foreground hover:text-foreground"
              >
                <X className="size-3.5" />
              </button>
            </li>
          ))}
        </ol>
      )}
      {songs.some((s) => isVideo(s.url)) && (
        <p className="text-xs text-muted-foreground">
          {t(
            "Une vidéo se joue sur l'enceinte du navigateur : son son passe dans la table, son image s'affiche derrière l'histogramme. Une enceinte Sonos ne la joue pas."
          )}
        </p>
      )}
      <div className="rounded-xl border p-2">
        <div className="mb-1 flex flex-wrap items-center gap-1 text-xs">
          {["", ...crumbs].map((c, i) => {
            const to = crumbs.slice(0, i).join("/")
            return (
              <span key={to} className="flex items-center gap-1">
                {i > 0 && (
                  <ChevronRight className="size-3 text-muted-foreground" />
                )}
                <button
                  type="button"
                  onClick={() => setPath(to)}
                  className={
                    i === crumbs.length
                      ? "font-semibold"
                      : "text-muted-foreground hover:underline"
                  }
                >
                  {c || t("Albums")}
                </button>
              </span>
            )
          })}
          {playable.length > 0 && (
            <Button
              size="sm"
              variant="outline"
              className="ml-auto h-7"
              onClick={() => onChange([...songs, ...playable])}
            >
              <Plus /> {t("Tout l'album")}
            </Button>
          )}
        </div>
        {folder.data?.problem ? (
          <p className="text-xs text-muted-foreground">{folder.data.problem}</p>
        ) : (
          <div className="grid max-h-48 gap-0.5 overflow-y-auto">
            {(folder.data?.folders ?? []).map((f) => (
              <button
                key={`d-${f}`}
                type="button"
                onClick={() => setPath(path ? `${path}/${f}` : f)}
                className="flex items-center gap-2 rounded-md px-1.5 py-1 text-left text-sm hover:bg-muted"
              >
                <Folder className="size-3.5 text-muted-foreground" /> {f}
              </button>
            ))}
            {(folder.data?.tracks ?? []).map((s) => (
              <button
                key={`t-${s.name}`}
                type="button"
                onClick={() =>
                  onChange([...songs, { url: s.url, title: s.title }])
                }
                className="flex items-center gap-2 rounded-md px-1.5 py-1 text-left text-sm hover:bg-muted disabled:opacity-50"
              >
                <Plus className="size-3.5 text-muted-foreground" /> {s.title}
                {isVideo(s.url) && <VideoBadge />}
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  )
}
