import { describe, expect, it } from "vitest"
import type { DeviceView } from "@/lib/api"
import { lampAt } from "@/lib/live-light"

const deck = (state: Record<string, unknown>) =>
  ({ id: 1, state }) as unknown as DeviceView

describe("lampAt", () => {
  it("gives each lamp of an area its own colour when several are asked", () => {
    const d = deck({
      light_color: "#ff0000",
      light_colors: ["#00ff00"],
      light_effect: "fixed",
    })
    const s = d.state as Record<string, unknown>
    const [, a] = lampAt(d, s, { index: 0, count: 2 }, null, null, null, 0)
    const [, b] = lampAt(d, s, { index: 1, count: 2 }, null, null, null, 0)
    expect(a).toEqual([1, 0, 0])
    expect(b).toEqual([0, 1, 0])
  })

  it("keeps one colour on every lamp when only one is asked", () => {
    const d = deck({ light_color: "#0000ff", light_effect: "fixed" })
    const s = d.state as Record<string, unknown>
    const [, b] = lampAt(d, s, { index: 1, count: 2 }, null, null, null, 0)
    expect(b).toEqual([0, 0, 1])
  })

  it("moves the colours on along the hits, with the music", () => {
    // A song that jumps from quiet to loud every second: each jump is a hit.
    const profile = new Uint8Array(100).map((_, k) => (k % 10 < 5 ? 0 : 255))
    const d = deck({
      light_color: "#ff0000",
      light_colors: ["#00ff00"],
      light_effect: "beat",
      light_speed: "fast",
      track_url: "/media/a.mp3",
    })
    const s = d.state as Record<string, unknown>
    const at = (song: number) =>
      lampAt(d, s, { index: 0, count: 2 }, profile, null, song, song)[1]
    const first = at(400)
    at(550)
    const later = at(1000)
    expect(first).not.toEqual(later)
  })

  it("lights the whole room on each kick, fast, in two opposite colours", () => {
    const profile = new Uint8Array(100).fill(200)
    const d = deck({
      light_color: "#ff0000",
      light_effect: "beat",
      light_speed: "fast",
      track_url: "/media/kicks.mp3",
    })
    const s = d.state as Record<string, unknown>
    const kicks = [1000, 1500]
    const lamp = (index: number, song: number) =>
      lampAt(d, s, { index, count: 2 }, profile, kicks, song, song)
    lamp(0, 900)
    const [a, ca] = lamp(0, 1000)
    const [b, cb] = lamp(1, 1000)
    expect(a).toBeGreaterThan(0.9)
    expect(b).toBeGreaterThan(0.9)
    expect(ca.map((c, k) => c + cb[k])).toEqual([1, 1, 1])
    lamp(0, 1200)
    expect(lamp(0, 1320)[0]).toBeLessThan(0.25)
  })

  it("strobes on the drop, fast", () => {
    const profile = new Uint8Array(100).map((_, k) => (k < 50 ? 40 : 230))
    const d = deck({
      light_color: "#ff0000",
      light_effect: "beat",
      light_speed: "fast",
      track_url: "/media/drop.mp3",
    })
    const s = d.state as Record<string, unknown>
    const at = (song: number) =>
      lampAt(d, s, { index: 0, count: 2 }, profile, [5000, 5500], song, song)
    at(4900)
    expect(at(5000)[1]).toEqual([1, 1, 1])
    expect(at(5040)[1]).not.toEqual([1, 1, 1])
    expect(at(5120)[1]).toEqual([1, 1, 1])
  })
})
