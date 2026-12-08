import { describe, expect, it } from "vitest"
import type { AgendaItem } from "@/lib/api"
import { agendaOf } from "@/lib/agenda"

const item = (over: Partial<AgendaItem>): AgendaItem => ({
  source: "automation",
  id: 1,
  name: "x",
  at: 0,
  until: null,
  done: false,
  trigger: "time",
  types: [],
  scene: null,
  devices: [],
  installations: [],
  ...over,
})

describe("agendaOf", () => {
  // Installation 1 is chosen: its zone is device 10 and its shutter device 11. Installation 2
  // has zone 20 and shutter 21.
  const shown = new Set([10, 11])
  const mine = [
    item({ source: "airzone", id: "a", installations: [1] }),
    item({ id: 2, devices: [11] }),
    item({ id: 3, devices: [21, 10] }),
    item({ source: "timer", id: 4, installations: [1] }),
    item({ id: 5 }),
  ]
  const theirs = [
    item({ source: "airzone", id: "b", installations: [2] }),
    item({ source: "airzone", id: "c" }),
    item({ id: 6, devices: [21] }),
    item({ source: "timer", id: 7, installations: [2] }),
    item({ source: "timer", id: 8, devices: [20, 21] }),
  ]

  it("leaves out what belongs to another installation", () => {
    expect(agendaOf([...mine, ...theirs], 1, shown)).toEqual(mine)
  })

  it("shows everything before an installation is chosen", () => {
    expect(agendaOf([...mine, ...theirs], null, shown)).toHaveLength(10)
  })
})
