import type { DeviceGrant, DeviceView } from "@/lib/api"
import { devicePart } from "@/components/share-parts"

/** This server, as a home of the rights. */
export const LOCAL_HOME = 0

export type Level = DeviceGrant["permission"]

const RANK: Record<Level, number> = { none: 0, read: 1, control: 2, admin: 3 }

/** The most of two levels. */
export const most = (a: Level, b: Level): Level => (RANK[a] >= RANK[b] ? a : b)

/** The home a device belongs to: the server that shares it, the one of its installation, or this one. */
export function homeOf(
  d: { node_id?: number | null; installation_id: number | null },
  installations: { id: number; node_id: number | null }[]
): number {
  if (d.node_id != null) return d.node_id
  if (d.installation_id != null)
    return (
      installations.find((i) => i.id === d.installation_id)?.node_id ??
      LOCAL_HOME
    )
  return LOCAL_HOME
}

export function grantOf(
  grants: DeviceGrant[],
  home: number,
  scope: DeviceGrant["scope"],
  ref = ""
): DeviceGrant | undefined {
  return grants.find(
    (g) => g.home === home && g.scope === scope && g.ref === ref
  )
}

/** What the whole home, the part and the room give a device (its own grant left aside). */
export function inherited(
  grants: DeviceGrant[],
  home: number,
  d: Pick<DeviceView, "kind" | "traits" | "room_id">
): Level {
  const part = devicePart(d)
  return grants
    .filter((g) => g.home === home)
    .filter(
      (g) =>
        g.scope === "all" ||
        (g.scope === "part" && g.ref === part) ||
        (g.scope === "room" && d.room_id != null && g.ref === String(d.room_id))
    )
    .reduce<Level>((l, g) => most(l, g.permission), "none")
}

/** What a device ends with: its own grant decides, else what it inherits (as the server judges). */
export function effective(
  grants: DeviceGrant[],
  home: number,
  d: Pick<DeviceView, "id" | "kind" | "traits" | "room_id">
): Level {
  const own = grantOf(grants, home, "device", String(d.id))
  const level = own ? own.permission : inherited(grants, home, d)
  return level === "admin" ? "control" : level
}

/** The grants with this one set (`null`: removed). */
export function withGrant(
  grants: DeviceGrant[],
  home: number,
  scope: DeviceGrant["scope"],
  ref: string,
  level: Level | null
): DeviceGrant[] {
  const rest = grants.filter(
    (g) => !(g.home === home && g.scope === scope && g.ref === ref)
  )
  return level === null
    ? rest
    : [...rest, { home, scope, ref, permission: level }]
}

/** The level of the whole home, or « custom » once something finer is set. */
export function homeLevel(
  grants: DeviceGrant[],
  home: number
): Level | "custom" {
  const mine = grants.filter((g) => g.home === home)
  const all = grantOf(grants, home, "all")
  if (mine.some((g) => g.scope !== "all")) return "custom"
  return all?.permission ?? "none"
}

/** The grants with the whole home set to one level, its finer grants dropped (`none`: nothing left). */
export function withHomeLevel(
  grants: DeviceGrant[],
  home: number,
  level: Level
): DeviceGrant[] {
  const rest = grants.filter((g) => g.home !== home)
  return level === "none"
    ? rest
    : [...rest, { home, scope: "all", ref: "", permission: level }]
}
