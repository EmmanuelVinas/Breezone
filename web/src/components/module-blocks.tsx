import { useEffect, useRef, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2 } from "lucide-react"
import { toast } from "sonner"
import type { DeviceView, TraitField, TraitInfo, UiBlock } from "@/lib/api"
import { api } from "@/lib/api"
import { errorText } from "@/lib/format"
import { lang, t } from "@/lib/i18n"
import { Confirm } from "@/components/confirm"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"

/** How often a flow asks the device where it is, while it waits for the user. */
const POLL_MS = 2000

type Action = TraitInfo["actions"][number]

const words = (v: unknown): string[] =>
  typeof v === "string"
    ? [v]
    : Array.isArray(v)
      ? v.filter((x): x is string => typeof x === "string")
      : []

function hasTrait(d: DeviceView, name: string) {
  return d.traits.some((x) => x.split("@")[0] === name)
}

function useTrait(name: unknown) {
  const catalog = useQuery({
    queryKey: ["traits"],
    queryFn: api.traits,
    staleTime: Infinity,
  })
  return typeof name === "string"
    ? catalog.data?.find((x) => x.trait === name)
    : undefined
}

function useAct(d: DeviceView | undefined, trait: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: ({
      action,
      params,
    }: {
      action: string
      params: Record<string, unknown>
    }) => api.act(d!.id, trait, action, params),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
}

/** The form of an action's parameters (those not `fixed`), sent when validated. */
function ActionDialog({
  open,
  onOpenChange,
  title,
  description,
  action,
  state,
  fixed,
  pending,
  onSend,
}: {
  open: boolean
  onOpenChange: (o: boolean) => void
  title: string
  description?: string
  action: Action
  state: Record<string, unknown>
  fixed: Record<string, unknown>
  pending: boolean
  onSend: (params: Record<string, unknown>) => void
}) {
  const asked = action.params.filter((p) => !(p.name in fixed))
  const [values, setValues] = useState<Record<string, unknown>>({})
  const set = (name: string, v: unknown) =>
    setValues((old) => ({ ...old, [name]: v }))
  const missing = asked.some(
    (p) =>
      !p.optional &&
      p.type !== "bool" &&
      String(values[p.name] ?? "").trim() === ""
  )
  const value = (p: TraitField) =>
    p.type === "integer" || p.type === "number"
      ? Number(values[p.name])
      : p.type === "bool"
        ? values[p.name] === true
        : String(values[p.name] ?? "").trim()
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (!o) setValues({})
        onOpenChange(o)
      }}
    >
      <DialogContent className="sm:max-w-md">
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault()
            if (missing) return
            const params = { ...fixed }
            for (const p of asked)
              if (p.type === "bool" || String(values[p.name] ?? "") !== "")
                params[p.name] = value(p)
            onSend(params)
          }}
        >
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            {description && (
              <DialogDescription>{description}</DialogDescription>
            )}
          </DialogHeader>
          {asked.map((p) => {
            const id = `param-${action.name}-${p.name}`
            if (p.type === "bool")
              return (
                <label key={p.name} className="flex items-center gap-2 text-sm">
                  <Checkbox
                    checked={values[p.name] === true}
                    onCheckedChange={(v) => set(p.name, v === true)}
                  />
                  {p.label[lang()]}
                </label>
              )
            const suggestions = p.values_from ? words(state[p.values_from]) : []
            return (
              <div key={p.name} className="grid gap-1.5">
                <Label htmlFor={id}>{p.label[lang()]}</Label>
                <Input
                  id={id}
                  type={
                    p.type === "integer" || p.type === "number"
                      ? "number"
                      : "text"
                  }
                  list={suggestions.length ? `${id}-list` : undefined}
                  value={String(values[p.name] ?? "")}
                  onChange={(e) => set(p.name, e.target.value)}
                  autoComplete="off"
                />
                {suggestions.length > 0 && (
                  <datalist id={`${id}-list`}>
                    {suggestions.map((s) => (
                      <option key={s} value={s} />
                    ))}
                  </datalist>
                )}
              </div>
            )
          })}
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => onOpenChange(false)}
            >
              {t("Annuler")}
            </Button>
            <Button type="submit" disabled={missing || pending}>
              {pending && <Loader2 className="animate-spin" />}
              {action.label[lang()]}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** One entry of a list and the actions offered on it. */
function ItemRow({
  d,
  trait,
  entry,
  param,
  actions,
  confirm,
}: {
  d: DeviceView
  trait: TraitInfo
  entry: string
  param: string
  actions: Action[]
  confirm: string[]
}) {
  const act = useAct(d, trait.trait)
  const [asking, setAsking] = useState<Action | null>(null)
  const disabled = !d.can_control || !d.available || act.isPending
  const state = (d.state ?? {}) as Record<string, unknown>
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 py-2">
      <span className="min-w-0 truncate text-sm font-medium">{entry}</span>
      <div className="flex flex-wrap gap-1.5">
        {actions.map((a) => {
          const more = a.params.some((p) => p.name !== param)
          const run = () =>
            more
              ? setAsking(a)
              : act.mutate({ action: a.name, params: { [param]: entry } })
          const button = (
            <Button
              key={a.name}
              size="sm"
              variant={confirm.includes(a.name) ? "ghost" : "outline"}
              className={
                confirm.includes(a.name) ? "text-destructive" : undefined
              }
              disabled={disabled}
              onClick={confirm.includes(a.name) ? undefined : run}
            >
              {a.label[lang()]}
            </Button>
          )
          return confirm.includes(a.name) ? (
            <Confirm
              key={a.name}
              title={t("{action} « {entry} » ?", {
                action: a.label[lang()],
                entry,
              })}
              description={d.name}
              onConfirm={run}
            >
              {button}
            </Confirm>
          ) : (
            button
          )
        })}
      </div>
      {asking && (
        <ActionDialog
          open
          onOpenChange={(o) => !o && setAsking(null)}
          title={`${asking.label[lang()]} « ${entry} »`}
          description={d.name}
          action={asking}
          state={state}
          fixed={{ [param]: entry }}
          pending={act.isPending}
          onSend={(params) =>
            act.mutate(
              { action: asking.name, params },
              { onSuccess: () => setAsking(null) }
            )
          }
        />
      )}
    </div>
  )
}

/**
 * The entries of a list of each device with the trait (`items` block): the buttons of each remote,
 * with the actions the module names (try, rename, delete).
 */
export function ItemsBlock({
  devices,
  block,
}: {
  devices: DeviceView[]
  block: UiBlock
}) {
  const trait = useTrait(block.trait)
  if (!trait) return null
  const field = typeof block.field === "string" ? block.field : ""
  const param = typeof block.param === "string" ? block.param : ""
  const actions = words(block.actions)
    .map((n) => trait.actions.find((a) => a.name === n))
    .filter((a): a is Action => !!a)
  const confirm = words(block.confirm)
  const shown = devices.filter((d) => hasTrait(d, trait.trait))
  if (!shown.length) return null
  return (
    <>
      {shown.map((d) => {
        const entries = words((d.state as Record<string, unknown>)?.[field])
        return (
          <Card key={d.id} className="rounded-3xl">
            <CardHeader>
              <CardTitle>{d.name}</CardTitle>
              <CardDescription>
                {trait.state.find((f) => f.name === field)?.label[lang()]}
              </CardDescription>
            </CardHeader>
            <CardContent className="grid divide-y">
              {entries.map((e) => (
                <ItemRow
                  key={e}
                  d={d}
                  trait={trait}
                  entry={e}
                  param={param}
                  actions={actions}
                  confirm={confirm}
                />
              ))}
            </CardContent>
          </Card>
        )
      })}
    </>
  )
}

/**
 * A guided step by step of a device with the trait (`flow` block): its start action asks its
 * parameters, then the device's enum field says each step, in the words of its values, with the
 * actions of that step; the device is asked again every two seconds while it waits for the user.
 */
export function FlowBlock({
  devices,
  block,
}: {
  devices: DeviceView[]
  block: UiBlock
}) {
  const trait = useTrait(block.trait)
  const d = trait && devices.find((x) => hasTrait(x, trait.trait))
  const act = useAct(d, trait?.trait ?? "")
  const [asking, setAsking] = useState(false)
  const state = (d?.state ?? {}) as Record<string, unknown>
  const field = trait?.state.find((f) => f.name === block.state)
  const step = field ? state[field.name] : null
  const current = typeof step === "string" ? step : null
  const waiting = current !== null && words(block.waiting).includes(current)
  const poll = typeof block.poll === "string" ? block.poll : null
  const busy = useRef(false)
  const id = d?.id

  useEffect(() => {
    if (!waiting || !poll || id === undefined || !trait) return
    const timer = setInterval(() => {
      if (busy.current) return
      busy.current = true
      act.mutate(
        { action: poll, params: {} },
        { onSettled: () => (busy.current = false) }
      )
    }, POLL_MS)
    return () => clearInterval(timer)
    // `act` changes at each render: the timer only follows the step.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [waiting, poll, id, trait])

  if (!trait || !d || !field) return null
  const start = trait.actions.find((a) => a.name === block.start)
  if (!start) return null
  const steps =
    block.steps && typeof block.steps === "object"
      ? (block.steps as Record<string, unknown>)
      : {}
  const offered = current
    ? words(steps[current])
        .map((n) => trait.actions.find((a) => a.name === n))
        .filter((a): a is Action => !!a)
    : []
  const context = words(block.context)
    .map((k) => state[k])
    .filter((v): v is string => typeof v === "string" && v !== "")
  const disabled = !d.can_control || !d.available
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div className="grid gap-1.5">
          <CardTitle>{start.label[lang()]}</CardTitle>
          <CardDescription>{d.name}</CardDescription>
        </div>
        {!current && (
          <Button size="sm" disabled={disabled} onClick={() => setAsking(true)}>
            {start.label[lang()]}
          </Button>
        )}
      </CardHeader>
      {current && (
        <CardContent className="grid gap-4">
          {context.length > 0 && (
            <div className="text-sm font-medium">{context.join(" · ")}</div>
          )}
          <div className="flex items-start gap-3 rounded-2xl bg-muted/50 p-4 text-sm">
            {waiting && (
              <Loader2 className="mt-0.5 size-4 shrink-0 animate-spin text-primary" />
            )}
            <span>{field.value_labels?.[current]?.[lang()] ?? current}</span>
          </div>
          <div className="flex flex-wrap gap-2">
            {offered.map((a, i) => (
              <Button
                key={a.name}
                size="sm"
                variant={i === 0 && offered.length > 1 ? "default" : "outline"}
                disabled={disabled || act.isPending}
                onClick={() => act.mutate({ action: a.name, params: {} })}
              >
                {a.label[lang()]}
              </Button>
            ))}
          </div>
        </CardContent>
      )}
      {asking && (
        <ActionDialog
          open
          onOpenChange={setAsking}
          title={start.label[lang()]}
          description={d.name}
          action={start}
          state={state}
          fixed={{}}
          pending={act.isPending}
          onSend={(params) =>
            act.mutate(
              { action: start.name, params },
              { onSuccess: () => setAsking(false) }
            )
          }
        />
      )}
    </Card>
  )
}

/** A block a module adds to its detail in Settings › Modules, with the devices of that source. */
export function SettingsBlock({
  devices,
  block,
}: {
  devices: DeviceView[]
  block: UiBlock
}) {
  if (block.block === "items")
    return <ItemsBlock devices={devices} block={block} />
  if (block.block === "flow")
    return <FlowBlock devices={devices} block={block} />
  return null
}
