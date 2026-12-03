import type { DeviceView } from "@/lib/api"
import { queryClient } from "@/lib/query-client"

/**
 * What a command asked of a device, kept over the readings that still give the old state: some
 * hardware (lights above all) reports its new state seconds after it took the command. Without
 * it, a switch stays put, or goes back, until the next reading that tells it.
 */

export const HOLD_MS = 20_000

/** Fields a device settles on; a shutter's move or a charge is followed by other means. */
const HELD = ["on", "brightness", "color_temp", "color", "mode", "profile"]

type Expected = { fields: Record<string, unknown>; until: number }

const expected = new Map<number, Expected>()

/** What `params` asks that is held: a colour or a white asked also sets the colour mode. */
function held(params: Record<string, unknown>) {
  const fields: Record<string, unknown> = {}
  for (const k of HELD) if (k in params) fields[k] = params[k]
  if (typeof params.color === "string" && !("mode" in params))
    fields.mode = "color"
  if (typeof params.color_temp === "number" && !("mode" in params))
    fields.mode = "white"
  return fields
}

export function expectState(
  id: number,
  params: Record<string, unknown>,
  now = Date.now()
) {
  const fields = held(params)
  if (Object.keys(fields).length === 0) return false
  const before = expected.get(id)
  expected.set(id, {
    fields: {
      ...(before && now < before.until ? before.fields : {}),
      ...fields,
    },
    until: now + HOLD_MS,
  })
  return true
}

export function forgetExpected(id: number) {
  expected.delete(id)
}

function same(read: unknown, asked: unknown) {
  // The hardware rounds on its own scale (a brightness out of 254, mireds).
  if (typeof read === "number" && typeof asked === "number")
    return Math.abs(read - asked) <= Math.max(1, Math.abs(asked) * 0.02)
  if (typeof read === "string" && typeof asked === "string")
    return read.toLowerCase() === asked.toLowerCase()
  return read === asked
}

/** The device to show: as read, with what was asked as long as it has not said it yet. */
export function withExpected(d: DeviceView, now = Date.now()): DeviceView {
  const e = expected.get(d.id)
  if (!e) return d
  const state = (d.state ?? {}) as Record<string, unknown>
  if (
    now >= e.until ||
    Object.entries(e.fields).every(([k, v]) => same(state[k], v))
  ) {
    expected.delete(d.id)
    return d
  }
  return { ...d, state: { ...state, ...e.fields } }
}

let refresh: ReturnType<typeof setTimeout> | undefined

/** Shows what was asked in the devices read, and reads them again once it is no longer held. */
export function showExpected() {
  queryClient.setQueryData<DeviceView[]>(["devices"], (list) =>
    list?.map((d) => withExpected(d))
  )
  clearTimeout(refresh)
  refresh = setTimeout(
    () => queryClient.invalidateQueries({ queryKey: ["devices"] }),
    HOLD_MS + 500
  )
}
