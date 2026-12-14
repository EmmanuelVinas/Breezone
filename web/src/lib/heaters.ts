import type { DeviceView, Room } from "@/lib/api"
import { stateNumber } from "@/lib/format"

/** The modes of an electric heater (`climate.heater`), in the order they are offered. */
export const HEATER_MODES = [
  "schedule",
  "comfort",
  "comfort_1",
  "comfort_2",
  "eco",
  "frost",
  "off",
] as const
export type HeaterMode = (typeof HEATER_MODES)[number]

export const isHeater = (d: DeviceView) => d.kind === "climate.heater"

export const isMode = (v: unknown): v is HeaterMode =>
  typeof v === "string" && (HEATER_MODES as readonly string[]).includes(v)

export function heaterMode(d: DeviceView): HeaterMode | null {
  const m = d.state?.mode
  return isMode(m) ? m : null
}

/** The modes a heater takes: those it lists, every mode when it lists none. */
export function heaterModes(d: DeviceView): HeaterMode[] {
  const list = d.state?.modes
  if (!Array.isArray(list) || list.length === 0) return [...HEATER_MODES]
  return HEATER_MODES.filter((m) => list.includes(m))
}

/** The heaters of a room, or a heater put in no room (on its own). */
export type HeaterRoom = {
  /** In the address of its page: `r<room id>`, or `d<device id>` for a heater in no room. */
  key: string
  name: string
  room: Room | null
  heaters: DeviceView[]
}

/** The heaters by room, in the order of the rooms; those in no room come last, one each. */
export function heaterRooms(
  devices: DeviceView[],
  rooms: Room[]
): HeaterRoom[] {
  const heaters = devices.filter(isHeater)
  const byRoom = [...rooms]
    .sort((a, b) => a.position - b.position)
    .map((room) => ({
      key: `r${room.id}`,
      name: room.name,
      room,
      heaters: heaters.filter((d) => d.room_id === room.id),
    }))
    .filter((r) => r.heaters.length > 0)
  const alone = heaters
    .filter((d) => !rooms.some((r) => r.id === d.room_id))
    .map((d) => ({ key: `d${d.id}`, name: d.name, room: null, heaters: [d] }))
  return [...byRoom, ...alone]
}

/** The modes every heater of the list takes: only those are offered for all of them at once. */
export function commonModes(heaters: DeviceView[]): HeaterMode[] {
  return HEATER_MODES.filter((m) =>
    heaters.every((d) => heaterModes(d).includes(m))
  )
}

/** The mode of the heaters when they share one, none when they differ. */
export function sharedMode(heaters: DeviceView[]): HeaterMode | null {
  const modes = new Set(heaters.map(heaterMode))
  if (modes.size !== 1) return null
  return [...modes][0]
}

const mean = (values: (number | null)[]) => {
  const v = values.filter((x): x is number => x !== null)
  return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null
}

/** What the room reads: the temperature of its heaters, else of a sensor; the humidity of a sensor. */
export function roomReadings(room: HeaterRoom, devices: DeviceView[]) {
  const sensors = room.room
    ? devices.filter(
        (d) =>
          d.room_id === room.room?.id &&
          d.traits.some((x) => x.startsWith("environment.sensor@"))
      )
    : []
  const temp =
    mean(room.heaters.map((d) => stateNumber(d, "room_temp"))) ??
    mean(sensors.map((d) => stateNumber(d, "temperature")))
  const humidity = mean(sensors.map((d) => stateNumber(d, "humidity")))
  const powers = room.heaters
    .map((d) => stateNumber(d, "power"))
    .filter((p): p is number => p !== null)
  const power = powers.length ? powers.reduce((a, b) => a + b, 0) : null
  return { temp, humidity, power }
}
