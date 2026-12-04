import { describe, expect, it } from "vitest"
import type { SharePartId } from "@/lib/api"
import { devicePart, partOf, PARTS } from "@/components/share-parts"

describe("the parts of a share", () => {
  it("follow the server's order, what the accounts read last", () => {
    expect(PARTS.map((p) => p.id)).toEqual([
      "climate",
      "energy",
      "solar",
      "lights",
      "shutters",
      "ventilation",
      "charging",
      "cameras",
      "other",
      "accounts",
    ])
  })

  it("hold no device for what the accounts read", () => {
    expect(partOf("accounts").types).toEqual([])
    expect(devicePart({ kind: "plug", traits: ["switch.relay@1"] })).toBe(
      "other"
    )
  })

  it("fall back to the other devices for a part this version does not know", () => {
    expect(partOf("garden" as SharePartId).id).toBe("other")
  })
})
