import { describe, expect, it } from "vitest"
import type { Automation, Installation, Routine } from "@/lib/api"
import { firstSteps } from "@/lib/first-steps"

function installation(id: number, node?: number): Installation {
  return {
    id,
    name: node ? "Bureau" : "Maison",
    location: null,
    host: "",
    port: 3000,
    enabled: true,
    access: node ? "node" : "local",
    node: node
      ? { id: node, name: "Bureau", state: "online" as never }
      : undefined,
    controllable: true,
    rights: { zones: true, routines: true, schedules: true, admin: true },
    record_demand: false,
    airzone: true,
    connection: {} as Installation["connection"],
    zones: [],
  }
}

const maison = installation(1)
const bureau = installation(2, 7)
const installations = [maison, bureau]

const routine = (actions: Routine["actions"]) =>
  ({ id: 1, name: "Je pars", actions }) as Routine
const automation = (device_id: number) =>
  ({
    id: 1,
    triggers: [],
    conditions: [],
    actions: [{ kind: "device", device_id, action: "on" }],
  }) as unknown as Automation

// The office (another server's installation) has a zone, a shared light, a routine and a rule.
const office = {
  devices: [
    { id: 20, installation_id: 2, room_id: 10 },
    { id: 21, installation_id: null, node_id: 7, room_id: 11 },
  ],
  routines: [
    routine([{ installation_id: 2, system_id: 1, zone_id: 1, on: true }]),
    routine([{ device_id: 21, action: "on" } as never]),
  ],
  automations: [automation(21)],
}
const done = (steps: ReturnType<typeof firstSteps>) =>
  steps.filter((s) => s.done).map((s) => s.id)

describe("the first steps", () => {
  it("count nothing of another installation", () => {
    const steps = firstSteps({
      installation: maison,
      installations,
      ...office,
      sessions: [],
      users: null,
    })
    expect(done(steps)).toEqual([])
  })

  it("are ticked by what goes with the installation chosen", () => {
    const steps = firstSteps({
      installation: maison,
      installations,
      devices: [
        ...office.devices,
        { id: 1, installation_id: 1, room_id: 1 },
        { id: 2, installation_id: null, room_id: 2 },
      ],
      routines: [
        ...office.routines,
        routine([{ installation_id: 1, system_id: 1, zone_id: 2, on: false }]),
      ],
      automations: [...office.automations, automation(2)],
      sessions: [
        { device_name: "Chrome · macOS (web)" },
        { device_name: "Pixel 8" },
      ],
      users: [{}, {}],
    })
    expect(done(steps)).toEqual([
      "device",
      "rooms",
      "routine",
      "automation",
      "app",
      "invite",
    ])
  })

  it("ask to put every device in a room, and to invite only of an administrator", () => {
    const steps = firstSteps({
      installation: maison,
      installations,
      devices: [{ id: 1, installation_id: 1, room_id: null }],
      routines: [],
      automations: [],
      sessions: [{ device_name: "Firefox · Linux (web)" }],
      users: null,
    })
    expect(steps.map((s) => s.id)).not.toContain("invite")
    expect(done(steps)).toEqual(["device"])
  })
})
