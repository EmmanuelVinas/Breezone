import { afterAll, beforeAll, describe, expect, it, vi } from "vitest"

vi.mock("@/lib/api", () => ({
  getAccessToken: async () => "token",
  mediaBoost: async () => 0,
}))

class FakeSocket {
  static last: FakeSocket | null = null
  static OPEN = 1
  readyState = 1
  sent: Record<string, unknown>[] = []
  onopen: (() => void) | null = null
  onmessage: ((e: { data: string }) => void) | null = null
  onclose: (() => void) | null = null
  onerror: (() => void) | null = null
  constructor() {
    FakeSocket.last = this
    setTimeout(() => this.onopen?.())
  }
  send(text: string) {
    this.sent.push(JSON.parse(text))
  }
  close() {}
  receive(msg: Record<string, unknown>) {
    this.onmessage?.({ data: JSON.stringify(msg) })
  }
  offers() {
    return this.sent.filter((m) => m.type === "player").length
  }
}

const realSocket = globalThis.WebSocket

beforeAll(() => {
  vi.stubGlobal("WebSocket", FakeSocket)
  HTMLMediaElement.prototype.play = function () {
    this.dispatchEvent(new Event("play"))
    return Promise.resolve()
  }
  HTMLMediaElement.prototype.pause = function () {
    this.dispatchEvent(new Event("pause"))
  }
})

afterAll(() => {
  vi.stubGlobal("WebSocket", realSocket)
})

describe("two tabs of one browser", () => {
  it("falls silent when another tab takes the speaker, and takes it back on asking", async () => {
    const { command, webPlayer } = await import("@/lib/web-player")
    webPlayer.start()
    await vi.waitFor(() =>
      expect(FakeSocket.last?.sent.length).toBeGreaterThan(0)
    )
    const ws = FakeSocket.last!
    ws.receive({ type: "hello" })
    expect(ws.offers()).toBe(1)

    command("play_url", { stream: 0, url: "/media/a.mp3", title: "a" })
    expect(webPlayer.stream(0).playing).toBe(true)

    ws.receive({ type: "player_replaced", player: "someone-else" })
    expect(webPlayer.stream(0).playing).toBe(true)

    ws.receive({ type: "player_replaced", player: webPlayer.id })
    expect(webPlayer.stream(0).playing).toBe(false)
    expect(webPlayer.stream(0).queue.map((s) => s.title)).toEqual(["a"])

    ws.receive({ type: "hello" })
    expect(ws.offers()).toBe(1)

    webPlayer.playHere()
    expect(ws.offers()).toBe(2)
  })
})
