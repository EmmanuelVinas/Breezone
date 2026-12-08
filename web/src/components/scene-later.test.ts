import { describe, expect, it } from "vitest"
import { minutesUntil } from "./scene-later"

describe("minutesUntil", () => {
  const now = new Date(2026, 11, 8, 15, 0, 0)

  it("counts to a time later today", () => {
    expect(minutesUntil("16:30", now)).toBe(90)
  })

  it("goes to tomorrow once the time is past", () => {
    expect(minutesUntil("14:00", now)).toBe(23 * 60)
    expect(minutesUntil("15:00", now)).toBe(24 * 60)
  })
})
