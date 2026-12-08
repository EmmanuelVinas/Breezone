import { useSyncExternalStore } from "react"
import { useQuery } from "@tanstack/react-query"
import { api, type DeviceView, type Installation, type Room } from "@/lib/api"

/** The installation chosen in « Mes installations », kept in this browser. */
const KEY = "breezone.last_installation"
const EVENT = "breezone:installation"

function read(): number | null {
  try {
    const v = Number(localStorage.getItem(KEY))
    return Number.isFinite(v) && v > 0 ? v : null
  } catch {
    return null
  }
}

export function rememberInstallation(id: number) {
  try {
    if (localStorage.getItem(KEY) === String(id)) return
    localStorage.setItem(KEY, String(id))
  } catch {
    /* storage blocked: the choice lasts this page only */
  }
  window.dispatchEvent(new Event(EVENT))
}

function subscribe(changed: () => void) {
  window.addEventListener(EVENT, changed)
  window.addEventListener("storage", changed)
  return () => {
    window.removeEventListener(EVENT, changed)
    window.removeEventListener("storage", changed)
  }
}

/** The id of the installation chosen, followed as it changes (other tabs too). */
export function useSelectedInstallationId() {
  return useSyncExternalStore(subscribe, read, () => null)
}

export const lastInstallationId = read

/** The installation chosen, else the first one (null without any). */
export function useChosenInstallation() {
  const id = useSelectedInstallationId()
  const list = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    staleTime: 60_000,
  }).data
  return list?.find((x) => x.id === id) ?? list?.[0] ?? null
}

/**
 * Whether a device goes with an installation: a zone with its own; a device another Breezone
 * server shares with that server's installations; a device of this server's modules with its own
 * installations (with every one when it has none). A device of a server none of whose
 * installations is here goes with this server's.
 */
export function goesWith(
  d: Pick<DeviceView, "installation_id" | "node_id">,
  inst: Installation | null | undefined,
  all: Installation[]
): boolean {
  if (!inst) return true
  if (d.installation_id != null) return d.installation_id === inst.id
  if (d.node_id != null && all.some((i) => i.node?.id === d.node_id))
    return inst.node?.id === d.node_id
  return inst.access !== "node" || !all.some((i) => i.access === "local")
}

/**
 * The rooms of an installation: those holding its devices ([mine]), and with this server's own
 * installations ([ours]) the rooms still empty. The rooms another server's devices were put in
 * (« Node · Room ») go with that server's installation only.
 */
export function roomsWith(
  rooms: Room[],
  all: Pick<DeviceView, "room_id">[],
  mine: Pick<DeviceView, "room_id">[],
  ours: boolean
): Room[] {
  const used = new Set(mine.map((d) => d.room_id))
  const filled = new Set(all.map((d) => d.room_id))
  return rooms.filter((r) => used.has(r.id) || (ours && !filled.has(r.id)))
}

/**
 * The rooms an installation shows and offers (see [roomsWith]): every room when none is chosen.
 * [devices]: every device of this server.
 */
export function roomsOf(
  rooms: Room[],
  devices: Pick<DeviceView, "room_id" | "installation_id" | "node_id">[],
  inst: Installation | null | undefined,
  all: Installation[]
): Room[] {
  if (!inst) return rooms
  const mine = devices.filter((d) => goesWith(d, inst, all))
  const ours = goesWith({ installation_id: null }, inst, all)
  return roomsWith(rooms, devices, mine, ours)
}

/** This server's own rooms: not those made for the devices another server shares. */
export function ownRooms(
  rooms: Room[],
  devices: Pick<DeviceView, "room_id" | "node_id">[]
): Room[] {
  return roomsWith(
    rooms,
    devices,
    devices.filter((d) => d.node_id == null),
    true
  )
}

/**
 * Every room of this server, other installations' included: only to name a room already chosen.
 * To list or offer rooms, [useChosenRooms].
 */
export function useAllRooms() {
  return useQuery({ queryKey: ["rooms"], queryFn: api.rooms })
}

/** The rooms of the installation chosen (see [roomsOf]); undefined while they are read. */
export function useChosenRooms(): Room[] | undefined {
  const all =
    useQuery({ queryKey: ["status"], queryFn: api.status, staleTime: 60_000 })
      .data ?? []
  const chosen = useChosenInstallation()
  const rooms = useAllRooms().data
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices }).data
  if (!rooms || !devices) return undefined
  return roomsOf(rooms, devices, chosen, all)
}

/** This server's own rooms (see [ownRooms]); undefined while they are read. */
export function useOwnRooms(): Room[] | undefined {
  const rooms = useAllRooms().data
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices }).data
  if (!rooms || !devices) return undefined
  return ownRooms(rooms, devices)
}

/** Whether a device goes with the installation chosen (see [goesWith]). */
export function useGoesWithChosen() {
  const all =
    useQuery({ queryKey: ["status"], queryFn: api.status, staleTime: 60_000 })
      .data ?? []
  const chosen = useChosenInstallation()
  return (d: Pick<DeviceView, "installation_id" | "node_id">) =>
    goesWith(d, chosen, all)
}

/**
 * The installations a page of automations works on: the one chosen (its schedules, scenes and
 * timers only), or all of them before any is chosen.
 */
export function useChosenInstallations() {
  const list =
    useQuery({ queryKey: ["status"], queryFn: api.status, staleTime: 60_000 })
      .data ?? []
  const chosen = useChosenInstallation()
  const shown = chosen ? list.filter((i) => i.id === chosen.id) : list
  return { chosen, installations: shown, ids: new Set(shown.map((i) => i.id)) }
}
