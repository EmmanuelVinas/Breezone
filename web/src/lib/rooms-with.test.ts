import { describe, expect, it } from "vitest"
import type { Installation, Room } from "@/lib/api"
import { ownRooms, roomsOf, roomsWith } from "@/lib/selected-installation"

const room = (id: number, name: string): Room => ({
  id,
  name,
  position: id,
  created_at: 0,
  icon: null,
})

// A server with its house (living room, kitchen, an empty attic) and the rooms an office shares.
const rooms = [
  room(1, "Salon"),
  room(2, "Cuisine"),
  room(3, "Grenier"),
  room(10, "Bureau · Open space"),
  room(11, "Bureau · Accueil"),
]
const house = [{ room_id: 1 }, { room_id: 2 }, { room_id: null }]
const office = [{ room_id: 10 }, { room_id: 11 }]
const all = [...house, ...office]
const ids = (list: Room[]) => list.map((r) => r.id)

describe("the rooms of an installation", () => {
  it("of another server are those its shared devices are in", () => {
    expect(ids(roomsWith(rooms, all, office, false))).toEqual([10, 11])
  })

  it("of this server are its own, empty ones included, not those received", () => {
    expect(ids(roomsWith(rooms, all, house, true))).toEqual([1, 2, 3])
  })

  it("of another server never show this server's empty rooms", () => {
    expect(ids(roomsWith(rooms, all, [], false))).toEqual([])
  })
})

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

// The house is this server's (an Airzone zone, a module's shutter); the office another server's,
// whose shared devices were put in « Bureau · … » rooms.
const maison = installation(1)
const bureau = installation(2, 7)
const installations = [maison, bureau]
const devices = [
  { room_id: 1, installation_id: 1 },
  { room_id: 2, installation_id: null },
  { room_id: null, installation_id: null },
  { room_id: 10, installation_id: null, node_id: 7 },
  { room_id: 11, installation_id: 2 },
]

describe("the rooms the installation chosen offers", () => {
  it("of this server leave out those made for another server's devices", () => {
    expect(ids(roomsOf(rooms, devices, maison, installations))).toEqual([
      1, 2, 3,
    ])
  })

  it("of another server are only those its devices are in", () => {
    expect(ids(roomsOf(rooms, devices, bureau, installations))).toEqual([
      10, 11,
    ])
  })

  it("are all of them before any installation exists", () => {
    expect(ids(roomsOf(rooms, devices, null, []))).toEqual([1, 2, 3, 10, 11])
  })

  it("of this server take those of another server with no installation here", () => {
    expect(ids(roomsOf(rooms, devices, maison, [maison]))).toEqual([
      1, 2, 3, 10,
    ])
  })

  it("keep a room of this server another server's device was also put in", () => {
    const shared = [
      ...devices,
      { room_id: 2, installation_id: null, node_id: 7 },
    ]
    expect(ids(roomsOf(rooms, shared, maison, installations))).toContain(2)
    expect(ids(roomsOf(rooms, shared, bureau, installations))).toContain(2)
  })
})

describe("the rooms this server shares", () => {
  it("are its own, not those another server shares with it", () => {
    expect(ids(ownRooms(rooms, devices))).toEqual([1, 2, 3, 11])
  })
})

// Every room of the server mixes the installations: the screens read them through
// selected-installation, which keeps those of the installation chosen.
describe("the screens", () => {
  const raw = import.meta.glob<string>(
    ["/src/**/*.{ts,tsx}", "!/src/**/*.test.{ts,tsx}"],
    { query: "?raw", import: "default", eager: true }
  )
  const sources = Object.entries(raw).map(([path, text]) => ({
    file: path.replace("/src/", ""),
    text,
  }))
  it("are all read", () => {
    expect(sources.length).toBeGreaterThan(100)
  })

  it("never read the rooms of the server themselves", () => {
    const readers = sources
      .filter(
        (s) =>
          /api\.rooms\b(?!\()/.test(s.text) ||
          /queryFn:\s*api\.rooms/.test(s.text)
      )
      .map((s) => s.file)
    expect(readers).toEqual(["lib/selected-installation.ts"])
  })

  // Every room, other installations' included: only to name a room already chosen.
  it("use every room only to name one", () => {
    const users = sources
      .filter(
        (s) =>
          s.file !== "lib/selected-installation.ts" &&
          /\buseAllRooms\b/.test(s.text)
      )
      .map((s) => s.file)
      .sort()
    expect(users).toEqual([
      "components/device-access-editor.tsx",
      "components/energy/sections.tsx",
      "components/overview/home-data.ts",
      "components/room-select.tsx",
      "components/rooms-tab.tsx",
      "components/share-parts.tsx",
    ])
  })

  it("offer a device only the rooms of the installation chosen", () => {
    const select = sources.find((s) => s.file === "components/room-select.tsx")!
    expect(select.text).toMatch(/useChosenRooms\(\)/)
    for (const s of sources)
      expect(s.text, s.file).not.toMatch(/<RoomSelect[^>]*\brooms=/)
  })
})
