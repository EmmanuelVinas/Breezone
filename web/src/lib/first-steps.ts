import type {
  Automation,
  DeviceView,
  Installation,
  Routine,
  Session,
} from "@/lib/api"
import { isDeviceAction } from "@/lib/api"
import { ruleDevices } from "@/lib/automation-devices"
import { goesWith } from "@/lib/selected-installation"

export type FirstStepId =
  "device" | "rooms" | "routine" | "automation" | "app" | "invite"

export type FirstStep = { id: FirstStepId; done: boolean }

type Device = Pick<DeviceView, "id" | "installation_id" | "node_id" | "room_id">

/**
 * The « Premiers pas » of the installation chosen, each ticked once done: what is counted is what
 * goes with it (its devices, the routines and automations that touch them), never another
 * installation's. [users]: every user of the server, for administrators only (null otherwise: no
 * one to invite).
 */
export function firstSteps(input: {
  installation: Installation | null
  installations: Installation[]
  devices: Device[]
  routines: Routine[]
  automations: Automation[]
  sessions: Pick<Session, "device_name">[]
  users: unknown[] | null
}): FirstStep[] {
  const { installation, installations } = input
  const mine = input.devices.filter((d) =>
    goesWith(d, installation, installations)
  )
  const mineIds = new Set(mine.map((d) => d.id))
  // The zones of an installation are driven by its id in a routine.
  const zonesOf = new Set(
    installation ? [installation.id] : installations.map((i) => i.id)
  )
  const steps: FirstStep[] = [
    { id: "device", done: mine.length > 0 },
    {
      id: "rooms",
      done: mine.length > 0 && mine.every((d) => d.room_id != null),
    },
    {
      id: "routine",
      done: input.routines.some((r) =>
        r.actions.some((a) =>
          isDeviceAction(a)
            ? mineIds.has(a.device_id)
            : zonesOf.has(a.installation_id)
        )
      ),
    },
    {
      id: "automation",
      done: input.automations.some((a) =>
        ruleDevices(a).some((id) => mineIds.has(id))
      ),
    },
    // The app signs in under the phone's name; the browsers' names end with « (web) ».
    {
      id: "app",
      done: input.sessions.some((s) => !s.device_name.endsWith("(web)")),
    },
  ]
  if (input.users) steps.push({ id: "invite", done: input.users.length > 1 })
  return steps
}
