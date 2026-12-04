import { describe, expect, it } from "vitest"
import type { DeviceView, Installation } from "@/lib/api"
import { goesWith } from "@/lib/selected-installation"
import { serverSettingsApply, settingsTabs } from "@/lib/settings-tabs"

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

const home = installation(1)
const office = installation(2, 7)
const all = [home, office]
const ids = (admin: boolean, applies: boolean) =>
  settingsTabs(admin, applies).map((x) => x.id)
const ADMINISTRATION = [
  "breezone",
  "servers",
  "users",
  "modules",
  "accounts",
  "rooms",
  "electricity",
]

describe("the settings of this server", () => {
  it("belong to its own installations", () => {
    expect(serverSettingsApply(home, all)).toBe(true)
  })

  it("do not belong to an installation another server shares", () => {
    expect(serverSettingsApply(office, all)).toBe(false)
  })

  it("belong to the installations it reaches when it has none of its own", () => {
    expect(serverSettingsApply(office, [office])).toBe(true)
  })

  it("apply before any installation exists, to add the first", () => {
    expect(serverSettingsApply(null, [])).toBe(true)
  })
})

describe("the tabs of the settings", () => {
  it("show the administration of the server with its own installation", () => {
    expect(ids(true, true)).toEqual([...ADMINISTRATION, "devices", "account"])
  })

  it("hide everything of the server with another server's installation", () => {
    const shown = ids(true, serverSettingsApply(office, all))
    for (const tab of ADMINISTRATION) expect(shown).not.toContain(tab)
    expect(shown).toEqual(["account"])
  })

  it("hide the devices signed in to this server with another server's installation", () => {
    expect(ids(false, serverSettingsApply(office, all))).toEqual(["account"])
  })

  it("show a user only their devices and account", () => {
    expect(ids(false, true)).toEqual(["devices", "account"])
  })
})

describe("a device", () => {
  const d = (
    x: Partial<Pick<DeviceView, "installation_id" | "node_id">>
  ): Pick<DeviceView, "installation_id" | "node_id"> => ({
    installation_id: null,
    ...x,
  })

  it("of this server's modules goes with its own installation only", () => {
    expect(goesWith(d({}), home, all)).toBe(true)
    expect(goesWith(d({}), office, all)).toBe(false)
  })

  it("shared by another server goes with that server's installation only", () => {
    expect(goesWith(d({ node_id: 7 }), office, all)).toBe(true)
    expect(goesWith(d({ node_id: 7 }), home, all)).toBe(false)
  })

  it("of an installation goes with it only", () => {
    expect(goesWith(d({ installation_id: 2 }), office, all)).toBe(true)
    expect(goesWith(d({ installation_id: 2 }), home, all)).toBe(false)
  })
})
