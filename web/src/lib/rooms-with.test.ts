import { describe, expect, it } from "vitest"
import type { Room } from "@/lib/api"
import { roomsWith } from "@/lib/selected-installation"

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
