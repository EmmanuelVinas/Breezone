import { describe, expect, it } from "vitest"
import type { DeviceAction, DeviceView } from "@/lib/api"
import { t } from "@/lib/i18n"
import { describeLight, momentLabel, shortestMs } from "./light-action"

const light = (
  params: Record<string, unknown>,
  more: Partial<DeviceAction> = {}
): DeviceAction => ({
  device_id: 1,
  trait: "light",
  action: "set",
  params,
  ...more,
})

describe("describeLight", () => {
  it("says a flash and what comes after", () => {
    expect(
      describeLight(
        light(
          { on: true, color: "#ff3b3b", brightness: 100 },
          { for_ms: 50, then: "restore" }
        )
      )
    ).toBe(
      `${t("rouge")} 100 %, ${t("{n} ms", { n: 50 })}, ${t("puis comme avant")}`
    )
    expect(
      describeLight(
        light({ on: true, color: "#3b82f6" }, { for_ms: 600_000, then: "off" })
      )
    ).toBe(`${t("bleu")}, ${t("{n} min", { n: 10 })}, ${t("puis s'éteindre")}`)
  })

  it("says a light set for good", () => {
    expect(describeLight(light({ on: false }))).toBe(t("éteindre"))
    expect(describeLight(light({ on: true, color_temp: 2700 }))).toBe(
      t("blanc {k} K", { k: 2700 })
    )
  })
})

describe("shortestMs", () => {
  it("is what the light tells, a second otherwise", () => {
    expect(
      shortestMs({ state: { flash_min_ms: 50 } } as unknown as DeviceView)
    ).toBe(50)
    expect(shortestMs({ state: { on: true } } as unknown as DeviceView)).toBe(
      1_000
    )
    expect(momentLabel(1_500)).toMatch(/^1[,.]5 s$/)
  })
})
