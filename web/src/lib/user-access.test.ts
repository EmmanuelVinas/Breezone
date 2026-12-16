import { describe, expect, it } from "vitest"
import type { DeviceGrant } from "@/lib/api"
import {
  effective,
  homeLevel,
  homeOf,
  inherited,
  withGrant,
  withHomeLevel,
} from "@/lib/user-access"

const zone = {
  id: 11,
  kind: "climate.zone",
  traits: ["climate.zone@1"],
  room_id: 5,
}
const lamp = { id: 20, kind: "light", traits: ["light@1"], room_id: 5 }
const g = (
  home: number,
  scope: DeviceGrant["scope"],
  ref: string,
  permission: DeviceGrant["permission"]
): DeviceGrant => ({ home, scope, ref, permission })

describe("the rights of a user", () => {
  it("find the home of a device: its server, its installation's, or this one", () => {
    const installations = [
      { id: 1, node_id: null },
      { id: 2, node_id: 7 },
    ]
    expect(homeOf({ node_id: 3, installation_id: null }, installations)).toBe(3)
    expect(homeOf({ node_id: null, installation_id: 2 }, installations)).toBe(7)
    expect(homeOf({ node_id: null, installation_id: 1 }, installations)).toBe(0)
    expect(
      homeOf({ node_id: null, installation_id: null }, installations)
    ).toBe(0)
  })

  it("give a zone what the climate or its room gives, the most winning", () => {
    const grants = [
      g(0, "part", "climate", "read"),
      g(0, "room", "5", "control"),
    ]
    expect(inherited(grants, 0, zone)).toBe("control")
    expect(inherited(grants, 7, zone)).toBe("none")
  })

  it("let the device's own grant decide, to hide it too", () => {
    const grants = [
      g(0, "part", "lights", "control"),
      g(0, "device", "20", "none"),
    ]
    expect(effective(grants, 0, lamp)).toBe("none")
    expect(effective(withGrant(grants, 0, "device", "20", null), 0, lamp)).toBe(
      "control"
    )
  })

  it("say « custom » once something finer than the whole home is set", () => {
    expect(homeLevel([], 0)).toBe("none")
    expect(homeLevel([g(0, "all", "", "read")], 0)).toBe("read")
    expect(
      homeLevel([g(0, "all", "", "read"), g(0, "room", "5", "control")], 0)
    ).toBe("custom")
    expect(homeLevel([g(7, "room", "5", "control")], 0)).toBe("none")
  })
  it("set the whole home to one level, dropping its finer grants only", () => {
    const grants = [
      g(0, "part", "climate", "read"),
      g(0, "device", "20", "none"),
      g(7, "room", "5", "control"),
    ]
    const read = withHomeLevel(grants, 0, "read")
    expect(read).toEqual([
      g(7, "room", "5", "control"),
      g(0, "all", "", "read"),
    ])
    expect(homeLevel(read, 0)).toBe("read")
    expect(withHomeLevel(grants, 0, "none")).toEqual([
      g(7, "room", "5", "control"),
    ])
  })
})
