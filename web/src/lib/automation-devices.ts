import type {
  AutomationCondition,
  AutomationInput,
  AutomationMeasure,
  AutomationStep,
  AutomationTrigger,
} from "@/lib/api"

const ofMeasure = (m: AutomationMeasure): number[] =>
  m.kind === "device" ? [m.device_id] : []

export const conditionDevices = (c: AutomationCondition): number[] =>
  c.kind === "group"
    ? c.conditions.flatMap(conditionDevices)
    : c.kind === "state"
      ? [c.device_id]
      : c.kind === "measure"
        ? ofMeasure(c.measure)
        : []

const triggerDevices = (w: AutomationTrigger): number[] =>
  w.kind === "state" || w.kind === "button"
    ? [w.device_id]
    : w.kind === "measure"
      ? ofMeasure(w.measure)
      : []

const stepDevices = (s: AutomationStep): number[] =>
  s.kind === "wait_until"
    ? conditionDevices(s.condition)
    : "device_id" in s
      ? [s.device_id]
      : []

type Rule = Pick<AutomationInput, "triggers" | "conditions" | "actions"> & {
  else?: AutomationStep[] | null
  over?: AutomationStep[] | null
}

/** Every device a rule reads or drives. */
export function ruleDevices(rule: Rule): number[] {
  return [
    ...rule.triggers.flatMap(triggerDevices),
    ...rule.conditions.flatMap(conditionDevices),
    ...[...rule.actions, ...(rule.else ?? []), ...(rule.over ?? [])].flatMap(
      stepDevices
    ),
  ]
}

/** The devices a rule names that no longer exist (deleted, or their module removed). */
export function goneDevices(rule: Rule, known: Set<number>): number[] {
  return [...new Set(ruleDevices(rule).filter((id) => !known.has(id)))]
}
