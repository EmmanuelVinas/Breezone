import { describe, expect, it } from "vitest"
import type { DeviceView } from "@/lib/api"
import { hasSettings, panelLight } from "@/lib/light-panel"

const light = (id: number, state: Record<string, unknown>): DeviceView =>
  ({
    id,
    name: `L${id}`,
    available: true,
    traits: ["light@1"],
    state,
  }) as unknown as DeviceView

const relay = light(1, { on: true })
const relayOff = light(2, { on: false })
const dimmer = light(3, { on: false, brightness: 40 })
const white = light(4, { on: true, brightness: 80, color_temp: 2700 })
const colour = light(5, { on: false, color: "#ff0000" })

describe("a light", () => {
  it("that only turns on and off has nothing more to set", () => {
    expect(hasSettings(relay)).toBe(false)
    expect(hasSettings(relayOff)).toBe(false)
  })

  it("with an intensity, a white or colours has settings", () => {
    expect(hasSettings(dimmer)).toBe(true)
    expect(hasSettings(white)).toBe(true)
    expect(hasSettings(colour)).toBe(true)
  })
})

describe("the panel beside the lights", () => {
  it("is not shown when every light only turns on and off", () => {
    expect(panelLight([relay, relayOff], null)).toBeNull()
    expect(panelLight([relay, relayOff], relay.id)).toBeNull()
  })

  it("shows the light chosen when it has settings", () => {
    expect(panelLight([relay, dimmer, white], dimmer.id)).toBe(dimmer)
  })

  it("never shows a light that only turns on and off, even chosen", () => {
    expect(panelLight([relay, dimmer, white], relay.id)).toBe(white)
  })

  it("shows first a lit light that has settings, else the first that has some", () => {
    expect(panelLight([relay, dimmer, white], null)).toBe(white)
    expect(panelLight([relayOff, dimmer, colour], null)).toBe(dimmer)
  })
})
