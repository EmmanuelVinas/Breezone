import { describe, expect, it } from "vitest"
import { goneDevices, ruleDevices } from "./automation-devices"

const rule = {
  triggers: [
    {
      kind: "sun" as const,
      event: "sunset" as const,
      offset_minutes: 15,
      days: [],
    },
    { kind: "button" as const, device_id: 7 },
  ],
  conditions: [
    {
      kind: "group" as const,
      match: "any" as const,
      conditions: [
        { kind: "state" as const, device_id: 3, field: "on", value: true },
        {
          kind: "measure" as const,
          measure: { kind: "device" as const, device_id: 4, field: "power" },
          op: "above" as const,
          value: 10,
        },
      ],
    },
  ],
  actions: [
    {
      kind: "device" as const,
      device_id: 1,
      trait: "cover",
      action: "close",
      params: {},
    },
    {
      kind: "device" as const,
      device_id: 12384,
      trait: "cover",
      action: "close",
      params: {},
    },
    { kind: "scene" as const, routine_id: 9 },
  ],
  else: [
    {
      kind: "wait_until" as const,
      condition: {
        kind: "state" as const,
        device_id: 5,
        field: "on",
        value: false,
      },
      for_seconds: 0,
      timeout_seconds: 60,
      on_timeout: "continue" as const,
    },
  ],
  over: [{ kind: "surplus" as const, device_id: 6, enabled: false }],
}

describe("ruleDevices", () => {
  it("finds the devices of triggers, conditions and every list of steps", () => {
    expect(ruleDevices(rule).sort((a, b) => a - b)).toEqual([
      1, 3, 4, 5, 6, 7, 12384,
    ])
  })
})

describe("goneDevices", () => {
  it("names the devices that no longer exist, once", () => {
    const known = new Set([1, 3, 4, 5, 6, 7])
    expect(
      goneDevices(
        { ...rule, actions: [...rule.actions, rule.actions[1]] },
        known
      )
    ).toEqual([12384])
  })

  it("names none once the step on the deleted device is removed", () => {
    const known = new Set([1, 3, 4, 5, 6, 7])
    expect(goneDevices({ ...rule, actions: [rule.actions[0]] }, known)).toEqual(
      []
    )
  })
})
