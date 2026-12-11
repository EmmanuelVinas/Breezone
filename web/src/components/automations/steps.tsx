import { Trash2 } from "lucide-react"
import type {
  AutomationStep,
  DeviceView,
  TraitField,
  TraitInfo,
} from "@/lib/api"
import type { ChargeMode, DeviceAction } from "@/lib/api"
import { number } from "@/lib/format"
import { t } from "@/lib/i18n"
import { deviceType, SCENE_TYPE } from "@/lib/device-icons"
import { fieldOf } from "@/lib/generic-device"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { describeLight, isLightSet } from "@/components/light-action"
import { ConditionEditor, newCondition } from "./conditions"
import type { Home, Option } from "./fields"
import {
  byType,
  MAX_ACTIONS,
  NumberInput,
  Pick,
  TIMEOUTS,
  WAITS,
  minutes,
  tl,
  traitsOf,
  valueLabel,
} from "./fields"
import { ROW, forOptions } from "./triggers"

/** The actions a rule can run on a device: `trait.action`. */
export function actionsOf(home: Home, d: DeviceView) {
  return traitsOf(home, d).flatMap((trait) =>
    trait.actions.map((a) => ({
      key: `${trait.trait}.${a.name}`,
      trait: trait.trait,
      action: a,
    }))
  )
}

/** The parameters shown: a zone keeps the three that matter in a rule. */
export function shownParams(trait: string, params: TraitField[]) {
  return trait === "climate.zone"
    ? params.filter((p) => ["on", "setpoint", "mode"].includes(p.name))
    : params
}

export function defaultParams(
  trait: string,
  params: TraitField[],
  state?: DeviceView["state"]
) {
  if (trait === "climate.zone") return { on: true }
  const out: Record<string, unknown> = {}
  const told = state as Record<string, unknown> | null | undefined
  for (const p of params
    .filter((p) => !p.optional)
    .map((p) => fieldOf(p, told)))
    out[p.name] =
      p.type === "bool"
        ? true
        : p.type === "enum" || p.values?.length
          ? p.values![0]
          : p.name === "minutes"
            ? 30
            : (p.min ?? 0)
  return out
}

export function deviceStep(home: Home, d: DeviceView): AutomationStep | null {
  const first = actionsOf(home, d)[0]
  if (!first) return null
  return {
    kind: "device",
    device_id: d.id,
    trait: first.trait,
    action: first.action.name,
    params: defaultParams(first.trait, first.action.params, d.state),
  }
}

type GroupStep = Extract<AutomationStep, { kind: "group" }>

/** The devices of a group: those of the modules of its type, in its room or anywhere. */
export function groupMembers(
  home: Home,
  g: Pick<GroupStep, "device_type" | "room_id">
) {
  return home.devices.filter(
    (d) =>
      d.installation_id === null &&
      deviceType(d).id === g.device_type &&
      (g.room_id == null || d.room_id === g.room_id)
  )
}

/** The actions every device of a group has. */
function groupActions(home: Home, members: DeviceView[]) {
  const [first, ...rest] = members
  if (!first) return []
  return actionsOf(home, first).filter((a) =>
    rest.every((d) => actionsOf(home, d).some((x) => x.key === a.key))
  )
}

const groupKey = (type: string, room: number | null | undefined) =>
  `group:${type}:${room ?? ""}`

/**
 * The groups worth offering: devices of the modules of the same type, two at least, in the same
 * room, and all those of a type in the home.
 */
export function groupOptions(home: Home, devices: DeviceView[]) {
  const modules = devices.filter(
    (d) => d.installation_id === null && home.drivable.has(d.id)
  )
  const out: {
    key: string
    type: string
    room: number | null
    label: string
    n: number
  }[] = []
  const types = [...new Set(modules.map((d) => deviceType(d).id))]
  for (const type of types) {
    const all = groupMembers(home, { device_type: type, room_id: null })
    if (all.length < 2 || !all.every((d) => home.drivable.has(d.id))) continue
    if (groupActions(home, all).length === 0) continue
    const label = deviceType(all[0]).label
    out.push({
      key: groupKey(type, null),
      type,
      room: null,
      label: t("{type} · toute la maison ({n})", {
        type: label,
        n: all.length,
      }),
      n: all.length,
    })
    for (const room of home.rooms ?? []) {
      const here = all.filter((d) => d.room_id === room.id)
      if (here.length < 2 || here.length === all.length) continue
      out.push({
        key: groupKey(type, room.id),
        type,
        room: room.id,
        label: t("{type} · {room} ({n})", {
          type: label,
          room: room.name,
          n: here.length,
        }),
        n: here.length,
      })
    }
  }
  return out
}

export function groupStep(
  home: Home,
  type: string,
  room: number | null
): AutomationStep | null {
  const first = groupActions(
    home,
    groupMembers(home, { device_type: type, room_id: room })
  )[0]
  if (!first) return null
  return {
    kind: "group",
    device_type: type,
    room_id: room,
    trait: first.trait,
    action: first.action.name,
    params: defaultParams(first.trait, first.action.params),
  }
}

export function ParamInput({
  field,
  value,
  onChange,
}: {
  field: TraitField
  value: unknown
  onChange: (v: unknown) => void
}) {
  const keep: Option[] = field.optional
    ? [["keep", t("{label} : inchangé", { label: tl(field.label) })]]
    : []
  if (field.type === "bool")
    return (
      <Pick
        value={value === undefined ? "keep" : String(value)}
        onChange={(v) => onChange(v === "keep" ? undefined : v === "true")}
        options={[
          ...keep,
          ["true", t("{label} : oui", { label: tl(field.label) })],
          ["false", t("{label} : non", { label: tl(field.label) })],
        ]}
        className="w-full lg:w-52"
      />
    )
  // An enum, or a choice among the values the device tells (a generic trait).
  if (field.type === "enum" || field.values?.length)
    return (
      <Pick
        value={value === undefined ? "keep" : String(value)}
        onChange={(v) => onChange(v === "keep" ? undefined : v)}
        options={[
          ...keep,
          ...field.values!.map((v): Option => [v, valueLabel(field, v)]),
        ]}
        className="w-full lg:w-52"
      />
    )
  return (
    <label className="flex items-center gap-2">
      <span className="text-sm text-muted-foreground">{tl(field.label)}</span>
      <NumberInput
        value={typeof value === "number" ? value : undefined}
        onChange={onChange}
        unit={field.unit}
        placeholder={field.optional ? t("facultatif") : undefined}
        min={field.min}
        max={field.max}
      />
    </label>
  )
}

/** The groups and devices a step may drive, by type: the groups of a type first in its section,
 * then its devices one by one. */
export function deviceTargets(home: Home): Option[] {
  const devices = home.devices.filter(
    (d) => home.drivable.has(d.id) && actionsOf(home, d).length > 0
  )
  const groups = groupOptions(home, devices)
  const targets: Option[] = []
  let lastType: string | undefined
  for (const { d, type } of byType(devices)) {
    if (type.id !== lastType)
      for (const g of groups.filter((g) => g.type === type.id))
        targets.push([g.key, g.label, type])
    lastType = type.id
    targets.push([`device:${d.id}`, d.name, type])
  }
  return targets
}

/** The device of a step, or a scene. */
export function TargetEditor({
  home,
  step,
  onChange,
  bare = false,
}: {
  home: Home
  step: Extract<AutomationStep, { kind: "device" | "group" | "scene" }>
  onChange: (s: AutomationStep) => void
  /** The device alone: its action and parameters are set elsewhere. */
  bare?: boolean
}) {
  // The scenes first: launching one is the most common action of a rule.
  const targets: Option[] = [
    ...home.scenes.map((s): Option => [`scene:${s.id}`, s.name, SCENE_TYPE]),
    ...deviceTargets(home),
  ]
  const key =
    step.kind === "scene"
      ? `scene:${step.routine_id}`
      : step.kind === "group"
        ? groupKey(step.device_type, step.room_id)
        : `device:${step.device_id}`
  if (!targets.some(([k]) => k === key))
    targets.unshift([
      key,
      step.kind === "group"
        ? t("Groupe sans appareil")
        : t("Appareil indisponible"),
    ])
  return (
    <>
      <Pick
        value={key}
        onChange={(k) => {
          const [kind, id, room] = k.split(":")
          if (kind === "scene")
            return onChange({ kind: "scene", routine_id: Number(id) })
          if (kind === "group") {
            const next = groupStep(home, id, room ? Number(room) : null)
            if (next) onChange(next)
            return
          }
          const d = home.devices.find((x) => x.id === Number(id))
          const next = d && deviceStep(home, d)
          if (next) onChange(next)
        }}
        options={targets}
        className="w-full lg:w-64"
      />
      {!bare && (
        <StepActionEditor home={home} step={step} onChange={onChange} />
      )}
    </>
  )
}

/** The action and parameters of a step on a device or a group (nothing for a scene). */
export function StepActionEditor({
  home,
  step,
  onChange,
}: {
  home: Home
  step: Extract<AutomationStep, { kind: "device" | "group" | "scene" }>
  onChange: (s: AutomationStep) => void
}) {
  const device =
    step.kind === "device"
      ? home.devices.find((d) => d.id === step.device_id)
      : undefined
  const actions =
    step.kind === "group"
      ? groupActions(home, groupMembers(home, step))
      : device
        ? actionsOf(home, device)
        : []
  const chosen =
    step.kind === "scene"
      ? undefined
      : actions.find((a) => a.key === `${step.trait}.${step.action}`)
  return (
    <>
      {step.kind !== "scene" && actions.length > 1 && (
        <Pick
          value={`${step.trait}.${step.action}`}
          onChange={(k) => {
            const a = actions.find((x) => x.key === k)!
            onChange({
              ...step,
              trait: a.trait,
              action: a.action.name,
              params: defaultParams(
                a.trait,
                a.action.params,
                step.kind === "device"
                  ? home.devices.find((d) => d.id === step.device_id)?.state
                  : undefined
              ),
            })
          }}
          options={actions.map((a) => [a.key, tl(a.action.label)])}
          className="w-full lg:w-56"
        />
      )}
      {step.kind !== "scene" &&
        chosen &&
        shownParams(chosen.trait, chosen.action.params).map((p) => (
          <ParamInput
            key={p.name}
            field={fieldOf(
              p,
              step.kind === "device"
                ? (home.devices.find((d) => d.id === step.device_id)
                    ?.state as Record<string, unknown> | null)
                : null
            )}
            value={step.params[p.name]}
            onChange={(v) => {
              const params = { ...step.params }
              if (v === undefined) delete params[p.name]
              else params[p.name] = v
              onChange({ ...step, params })
            }}
          />
        ))}
    </>
  )
}

/** What the scenes need to drive the devices: the devices and the catalog of their traits. */
export type DeviceHome = { devices: DeviceView[]; traits: TraitInfo[] }

export function homeOf({ devices, traits }: DeviceHome): Home {
  return {
    devices,
    drivable: new Set(devices.map((d) => d.id)),
    traits,
    scenes: [],
    roles: { grid: false, solar: false, consumption: false },
  }
}

/** The devices a scene can drive (those with an action). */
export function drivableDevices(home: DeviceHome) {
  return home.devices.filter((d) => actionsOf(homeOf(home), d).length > 0)
}

/** A first action on this device (its first action, default parameters). */
export function newDeviceAction(
  home: DeviceHome,
  d: DeviceView
): DeviceAction | null {
  const step = deviceStep(homeOf(home), d)
  return step?.kind === "device"
    ? {
        device_id: step.device_id,
        trait: step.trait,
        action: step.action,
        params: step.params,
      }
    : null
}

/** "Salon : allumer · Luminosité 60 %". */
export function describeDeviceAction(home: DeviceHome, a: DeviceAction) {
  const device = home.devices.find((d) => d.id === a.device_id)
  if (!device) return t("Appareil indisponible")
  const found = actionsOf(homeOf(home), device).find(
    (x) => x.key === `${a.trait}.${a.action}`
  )
  if (!found) return device.name
  if (isLightSet(a))
    return t("{zone} : {actions}", {
      zone: device.name,
      actions: describeLight(a),
    })
  const on = a.params.on
  if (
    a.trait === "switch.relay" &&
    a.action === "set" &&
    typeof on === "boolean" &&
    Object.keys(a.params).length === 1
  )
    return t("{zone} : {actions}", {
      zone: device.name,
      actions: on ? t("Allumer") : t("Éteindre"),
    })
  const position = a.params.position
  if (
    a.trait === "cover.position" &&
    a.action === "set" &&
    typeof position === "number"
  )
    return t("{zone} : {actions}", {
      zone: device.name,
      actions:
        position <= 0
          ? t("Fermer")
          : position >= 100
            ? t("Ouvrir")
            : t("Ouvrir à {n} %", { n: position }),
    })
  const given = shownParams(found.trait, found.action.params).flatMap((p) => {
    const v = a.params[p.name]
    if (v === undefined || v === null) return []
    if (typeof v === "boolean")
      return [
        v
          ? t("{label} : oui", { label: tl(p.label) })
          : t("{label} : non", { label: tl(p.label) }),
      ]
    if (typeof v === "string") return [valueLabel(p, v)]
    return [`${tl(p.label)} ${v}${p.unit ? ` ${p.unit}` : ""}`]
  })
  return t("{zone} : {actions}", {
    zone: device.name,
    actions: [tl(found.action.label), ...given].join(" · "),
  })
}

/** The device, action and parameters of an action of a scene. */
export function DeviceActionEditor({
  home,
  action,
  onChange,
  bare,
}: {
  home: DeviceHome
  action: DeviceAction
  onChange: (a: DeviceAction) => void
  /** The device alone (a light, set by `LightSetting`). */
  bare?: boolean
}) {
  return (
    <TargetEditor
      bare={bare}
      home={homeOf(home)}
      step={{
        kind: "device",
        device_id: action.device_id,
        trait: action.trait,
        action: action.action,
        params: action.params,
      }}
      onChange={(s) =>
        s.kind === "device" &&
        onChange({
          ...action,
          device_id: s.device_id,
          trait: s.trait,
          action: s.action,
          params:
            s.device_id !== action.device_id &&
            isLightSet(s) &&
            isLightSet(action)
              ? action.params
              : s.params,
          ...(isLightSet(s) ? {} : { for_ms: null, then: null }),
        })
      }
    />
  )
}

/** The chargers a rule may drive. */
function chargers(home: Home) {
  return home.devices.filter(
    (d) =>
      home.drivable.has(d.id) &&
      d.installation_id === null &&
      d.traits.some((x) => x.startsWith("ev.charger@"))
  )
}

const CHARGE_KW = [1.4, 2.3, 3.7, 5, 7, 7.4, 11, 22]
const CHARGE_KWH = [5, 10, 15, 20, 30, 40, 50]

export function StepEditor({
  home,
  step,
  onChange,
}: {
  home: Home
  step: AutomationStep
  onChange: (s: AutomationStep) => void
}) {
  switch (step.kind) {
    case "device":
    case "group":
    case "scene":
      return <TargetEditor home={home} step={step} onChange={onChange} />
    case "wait":
      return (
        <>
          <span className="text-sm">{t("Attendre")}</span>
          <Pick
            value={String(step.seconds / 60)}
            onChange={(v) => onChange({ ...step, seconds: Number(v) * 60 })}
            options={WAITS.map((m) => [String(m), minutes(m)])}
            className="w-full lg:w-32"
          />
        </>
      )
    case "wait_until": {
      const c = step.condition
      return (
        <>
          <span className="text-sm">{t("Attendre que")}</span>
          {c.kind !== "group" && (
            <ConditionEditor
              home={home}
              condition={c}
              onChange={(condition) => onChange({ ...step, condition })}
            />
          )}
          <Pick
            value={String(step.for_seconds / 60)}
            onChange={(v) => onChange({ ...step, for_seconds: Number(v) * 60 })}
            options={forOptions()}
            className="w-full lg:w-44"
          />
          <Pick
            value={String(step.timeout_seconds / 60)}
            onChange={(v) =>
              onChange({ ...step, timeout_seconds: Number(v) * 60 })
            }
            options={TIMEOUTS.map((m) => [
              String(m),
              t("au plus {d}", { d: minutes(m) }),
            ])}
            className="w-full lg:w-36"
          />
          <Pick
            value={step.on_timeout}
            onChange={(v) =>
              onChange({ ...step, on_timeout: v as "continue" | "stop" })
            }
            options={[
              ["continue", t("puis continuer")],
              ["stop", t("sinon s'arrêter")],
            ]}
            className="w-full lg:w-40"
          />
        </>
      )
    }
    case "notify":
      return (
        <>
          <span className="text-sm">{t("Prévenir")}</span>
          <Input
            className="w-full lg:w-96"
            maxLength={200}
            value={step.message}
            placeholder={t("ex. Le surplus solaire charge la voiture")}
            onChange={(e) => onChange({ ...step, message: e.target.value })}
          />
        </>
      )
    case "surplus": {
      const target = (home.surplusTargets ?? []).find(
        (x) => x.device_id === step.device_id
      )
      const zone = target?.zone ?? step.mode !== undefined
      // Following it with its settings (a step of before has none: it followed as it was set).
      const follow = (device_id: number) => {
        const x = (home.surplusTargets ?? []).find(
          (d) => d.device_id === device_id
        )
        return {
          kind: "surplus" as const,
          device_id,
          enabled: true,
          power: x?.power ? Math.round(x.power) : x?.zone ? 1500 : 1000,
          min_on_minutes: 30,
          ...(x?.zone ? { mode: "heat" as const, setpoint: 20 } : {}),
        }
      }
      return (
        <>
          <Pick
            value={String(step.device_id)}
            onChange={(v) =>
              onChange(
                step.enabled
                  ? follow(Number(v))
                  : { ...step, device_id: Number(v) }
              )
            }
            options={(home.surplusTargets ?? []).map((l) => [
              String(l.device_id),
              l.name,
            ])}
            className="w-full lg:w-56"
          />
          <Pick
            value={String(step.enabled)}
            onChange={(v) =>
              onChange(
                v === "true"
                  ? follow(step.device_id)
                  : {
                      kind: "surplus",
                      device_id: step.device_id,
                      enabled: false,
                    }
              )
            }
            options={[
              ["true", t("suit le surplus solaire")],
              ["false", t("ne suit plus le surplus (remis comme avant)")],
            ]}
            className="w-full lg:w-72"
          />
          {step.enabled && step.power !== undefined && (
            <>
              {zone && (
                <>
                  <Pick
                    value={step.mode ?? "heat"}
                    onChange={(v) =>
                      onChange({ ...step, mode: v as "heat" | "cool" })
                    }
                    options={[
                      ["heat", t("chauffer")],
                      ["cool", t("rafraîchir")],
                    ]}
                    className="w-full lg:w-36"
                  />
                  <label className="flex items-center gap-2">
                    <span className="text-sm text-muted-foreground">
                      {t("à")}
                    </span>
                    <NumberInput
                      value={step.setpoint}
                      onChange={(v) => onChange({ ...step, setpoint: v })}
                      unit="°C"
                      min={10}
                      max={32}
                    />
                  </label>
                </>
              )}
              <label className="flex items-center gap-2">
                <span className="text-sm text-muted-foreground">
                  {zone ? t("Puissance estimée") : t("Puissance")}
                </span>
                <NumberInput
                  value={step.power}
                  onChange={(v) => onChange({ ...step, power: v })}
                  unit="W"
                  min={1}
                  max={20000}
                />
              </label>
              <label className="flex items-center gap-2">
                <span className="text-sm text-muted-foreground">
                  {t("En marche au moins")}
                </span>
                <NumberInput
                  value={step.min_on_minutes ?? 0}
                  onChange={(v) =>
                    onChange({ ...step, min_on_minutes: v ?? 0 })
                  }
                  unit="min"
                  min={0}
                  max={240}
                />
              </label>
              <label className="flex items-center gap-2">
                <span className="text-sm text-muted-foreground">
                  {t("Tolérance réseau")}
                </span>
                <NumberInput
                  value={step.tolerance ?? 0}
                  onChange={(v) => onChange({ ...step, tolerance: v ?? 0 })}
                  unit="W"
                  min={0}
                  max={5000}
                />
              </label>
            </>
          )}
        </>
      )
    }
    case "charger_profile": {
      const mode = step.mode ?? (step.profile_id != null ? "profile" : "free")
      const solar = step.solar ?? {}
      const kwPick = (
        value: number | null | undefined,
        onPick: (v: number | null) => void,
        none: string
      ) => (
        <Pick
          value={String(value ?? "none")}
          onChange={(v) => onPick(v === "none" ? null : Number(v))}
          options={[
            ...[...new Set([...CHARGE_KW, ...(value ? [value] : [])])]
              .sort((x, y) => x - y)
              .map((k) => [String(k), `${number(k, 1)} kW`] as Option),
            ["none", none],
          ]}
          className="w-full lg:w-40"
        />
      )
      return (
        <>
          <Pick
            value={String(step.device_id)}
            onChange={(v) => onChange({ ...step, device_id: Number(v) })}
            options={chargers(home).map((d) => [String(d.id), d.name])}
            className="w-full lg:w-56"
          />
          <Pick
            value={mode}
            onChange={(v) =>
              onChange({
                ...step,
                mode: v as ChargeMode,
                profile_id:
                  v === "profile"
                    ? (step.profile_id ?? home.chargeProfiles?.[0]?.id ?? null)
                    : null,
                solar: v === "solar" ? (step.solar ?? {}) : null,
              })
            }
            options={[
              ["profile", t("charge, jusqu'à")],
              ["off", t("ne charge pas")],
              ["solar", t("charge sur le surplus solaire")],
              ["free", t("laisse la borne faire")],
            ]}
            className="w-full lg:w-60"
          />
          {mode === "profile" && (
            <Pick
              value={String(step.profile_id ?? "max")}
              onChange={(v) =>
                onChange({
                  ...step,
                  profile_id: v === "max" ? null : Number(v),
                })
              }
              options={[
                ...(home.chargeProfiles ?? []).map(
                  (p) => [String(p.id), p.name] as Option
                ),
                ["max", t("son maximum")],
              ]}
              className="w-full lg:w-48"
            />
          )}
          {mode === "solar" && (
            <>
              <Pick
                value={solar.fixed ? "fixed" : "follow"}
                onChange={(v) =>
                  onChange({
                    ...step,
                    solar: {
                      ...solar,
                      fixed: v === "fixed",
                      kw: v === "fixed" ? (solar.kw ?? 2.3) : solar.kw,
                    },
                  })
                }
                options={[
                  ["follow", t("en suivant le surplus, au plus")],
                  ["fixed", t("à puissance fixe")],
                ]}
                className="w-full lg:w-60"
              />
              {kwPick(
                solar.kw,
                (kw) => onChange({ ...step, solar: { ...solar, kw } }),
                t("son maximum")
              )}
              <span className="text-sm">{t("dès un surplus de")}</span>
              {kwPick(
                solar.start_kw,
                (start_kw) =>
                  onChange({ ...step, solar: { ...solar, start_kw } }),
                t("son minimum (6 A)")
              )}
            </>
          )}
        </>
      )
    }
    case "charger_now": {
      const until = step.until ? "time" : step.kwh ? "kwh" : "unplug"
      return (
        <>
          <Pick
            value={String(step.device_id)}
            onChange={(v) => onChange({ ...step, device_id: Number(v) })}
            options={chargers(home).map((d) => [String(d.id), d.name])}
            className="w-full lg:w-56"
          />
          <span className="text-sm">{t("charge maintenant jusqu'à")}</span>
          <Pick
            value={String(step.kw ?? "max")}
            onChange={(v) =>
              onChange({ ...step, kw: v === "max" ? null : Number(v) })
            }
            options={[
              ...CHARGE_KW.map((k) => [String(k), `${k} kW`] as Option),
              ["max", t("son maximum")],
            ]}
            className="w-full lg:w-36"
          />
          <Pick
            value={until}
            onChange={(v) =>
              onChange({
                ...step,
                until: v === "time" ? "06:00" : null,
                kwh: v === "kwh" ? 10 : null,
              })
            }
            options={[
              ["unplug", t("jusqu'au débranchement")],
              ["time", t("jusqu'à une heure")],
              ["kwh", t("jusqu'à une énergie")],
            ]}
            className="w-full lg:w-52"
          />
          {until === "time" && (
            <Input
              type="time"
              className="w-full lg:w-32"
              value={step.until ?? "06:00"}
              onChange={(e) =>
                e.target.value && onChange({ ...step, until: e.target.value })
              }
            />
          )}
          {until === "kwh" && (
            <Pick
              value={String(step.kwh ?? 10)}
              onChange={(v) => onChange({ ...step, kwh: Number(v) })}
              options={CHARGE_KWH.map((k) => [String(k), `+${k} kWh`])}
              className="w-full lg:w-32"
            />
          )}
        </>
      )
    }
    case "restore":
      return (
        <span className="text-sm">
          {t(
            "Remettre comme avant les appareils pilotés plus haut dans cette liste"
          )}
        </span>
      )
  }
}

/** A list of steps (then, else), with the menu to add one. */
export function StepList({
  home,
  steps,
  onChange,
  before = [],
}: {
  home: Home
  steps: AutomationStep[]
  onChange: (s: AutomationStep[]) => void
  /** The steps run before these in the same run (what "put back" can undo). */
  before?: AutomationStep[]
}) {
  const firstTarget = home.devices.find(
    (d) => home.drivable.has(d.id) && actionsOf(home, d).length > 0
  )
  const charger = chargers(home)[0]
  const drivesDevice = [...before, ...steps].some(
    (s) => s.kind === "device" || s.kind === "group"
  )
  const kinds: Option[] = [
    ...(firstTarget ? [["device", t("Agir sur un appareil")] as Option] : []),
    ...(home.scenes.length ? [["scene", t("Lancer une scène")] as Option] : []),
    ["wait", t("Attendre")],
    ["wait_until", t("Attendre que…")],
    ["notify", t("Prévenir")],
    ...(charger
      ? [["charger_profile", t("Recharge de la borne")] as Option]
      : []),
    ...(charger ? [["charger_now", t("Charger maintenant")] as Option] : []),
    ...(home.surplusTargets?.length
      ? [["surplus", t("Suivre le surplus solaire")] as Option]
      : []),
    ...(drivesDevice ? [["restore", t("Remettre comme avant")] as Option] : []),
  ]
  const add = (k: string) => {
    let step: AutomationStep | null = null
    if (k === "device" && firstTarget) step = deviceStep(home, firstTarget)
    else if (k === "scene" && home.scenes[0])
      step = { kind: "scene", routine_id: home.scenes[0].id }
    else if (k === "wait") step = { kind: "wait", seconds: 600 }
    else if (k === "restore") step = { kind: "restore" }
    else if (k === "notify") step = { kind: "notify", message: "" }
    else if (k === "charger_profile" && charger)
      step = {
        kind: "charger_profile",
        device_id: charger.id,
        mode: "profile",
        profile_id: home.chargeProfiles?.[0]?.id ?? null,
      }
    else if (k === "surplus" && home.surplusTargets?.[0]) {
      const x = home.surplusTargets[0]
      step = {
        kind: "surplus",
        device_id: x.device_id,
        enabled: true,
        power: x.power ? Math.round(x.power) : x.zone ? 1500 : 1000,
        min_on_minutes: 30,
        ...(x.zone ? { mode: "heat" as const, setpoint: 20 } : {}),
      }
    } else if (k === "charger_now" && charger)
      step = { kind: "charger_now", device_id: charger.id, kw: 7 }
    else if (k === "wait_until") {
      const condition = newCondition("measure", home)!
      step = {
        kind: "wait_until",
        condition,
        for_seconds: 0,
        timeout_seconds: 3600,
        on_timeout: "continue",
      }
    }
    if (step) onChange([...steps, step])
  }
  return (
    <div className="grid gap-2">
      {steps.map((s, i) => (
        <div key={i} className={ROW}>
          <span className="grid size-6 shrink-0 place-items-center rounded-full bg-muted text-xs text-muted-foreground">
            {i + 1}
          </span>
          <StepEditor
            home={home}
            step={s}
            onChange={(next) =>
              onChange(steps.map((x, j) => (j === i ? next : x)))
            }
          />
          <RemoveButton
            onClick={() => onChange(steps.filter((_, j) => j !== i))}
          />
        </div>
      ))}
      {steps.length < MAX_ACTIONS ? (
        <Pick
          value=""
          placeholder={t("Ajouter une action…")}
          onChange={add}
          options={kinds}
          className="w-full lg:w-64"
        />
      ) : (
        <p className="text-xs text-muted-foreground">
          {t(
            "{max} actions au plus : pour en faire davantage, regroupez-les dans une routine ou une scène et lancez-la d'ici.",
            { max: MAX_ACTIONS }
          )}
        </p>
      )}
    </div>
  )
}

export function Section({
  badge,
  tone,
  hint,
  children,
}: {
  badge: string
  tone: string
  hint: string
  children: React.ReactNode
}) {
  return (
    <div className="grid gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <Badge variant="outline" className={tone}>
          {badge}
        </Badge>
        <span className="text-sm text-muted-foreground">{hint}</span>
      </div>
      {children}
    </div>
  )
}

export const WHEN_TONE = "border-warning/40 text-warning"
export const IF_TONE = "border-fan/40 text-fan"
export const THEN_TONE = "border-primary/40 text-primary"
export const ELSE_TONE = "border-muted-foreground/40 text-muted-foreground"

export function RemoveButton({ onClick }: { onClick: () => void }) {
  return (
    <Button
      variant="ghost"
      size="icon"
      className="lg:ml-auto"
      onClick={onClick}
      aria-label={t("Retirer")}
    >
      <Trash2 />
    </Button>
  )
}
