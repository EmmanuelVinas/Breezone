import { beforeAll, describe, expect, it, vi } from "vitest"
import { command, edit, webPlayer } from "@/lib/web-player"

const song = (title: string) => ({
  url: `/media/folder/sig/ambiance/${title}.mp3`,
  title,
})
const titles = (stream: number) =>
  webPlayer.stream(stream).queue.map((s) => s.title)

beforeAll(() => {
  // jsdom plays nothing: a player only says it plays or pauses.
  HTMLMediaElement.prototype.play = function () {
    this.dispatchEvent(new Event("play"))
    return Promise.resolve()
  }
  HTMLMediaElement.prototype.pause = function () {
    this.dispatchEvent(new Event("pause"))
  }
})

describe("the playlist of a stream", () => {
  const p = { queue: [song("a"), song("b"), song("c")], track: 2 }

  it("is replaced by a file played, and grows by those queued", () => {
    expect(edit(p, "play_url", song("x"), true)).toEqual({
      queue: [song("x")],
      track: 1,
      start: 1,
    })
    expect(edit(p, "queue_url", song("x"), true)).toMatchObject({ track: 2 })
    expect(edit(p, "queue_url", song("x"), false)).toMatchObject({
      track: 4,
      start: 4,
    })
  })

  it("keeps the title playing through inserts, moves and removals", () => {
    expect(
      edit(p, "insert_url", { ...song("x"), position: 1 }, true)
    ).toMatchObject({ track: 3 })
    expect(edit(p, "move_track", { track: 3, to: 1 }, true)).toMatchObject({
      queue: [song("c"), song("a"), song("b")],
      track: 3,
    })
    expect(edit(p, "remove_track", { track: 1 }, true)).toMatchObject({
      track: 1,
    })
    expect(edit(p, "remove_track", { track: 2 }, true)).toMatchObject({
      track: null,
      stop: true,
    })
    expect(edit(p, "play_track", { track: 9 }, true)).toBeNull()
  })
})

describe("this browser as a speaker", () => {
  it("plays each stream on its own, at the volume it is told", () => {
    command("play_url", { ...song("celebration"), stream: 0 })
    command("play_url", { ...song("one-more-time"), stream: 1 })
    command("queue_url", { ...song("wake-me-up"), stream: 1 })
    command("set", { volume: 0, stream: 0 })
    expect(webPlayer.stream(0)).toMatchObject({
      track: 1,
      playing: true,
      volume: 0,
    })
    expect(titles(1)).toEqual(["one-more-time", "wake-me-up"])
    command("next", { stream: 1 })
    expect(webPlayer.stream(1).track).toBe(2)
    command("set", { playing: false, stream: 1 })
    expect(webPlayer.stream(1).playing).toBe(false)
    command("set", { playing: true, stream: 7 })
    expect(webPlayer.stream(1).playing).toBe(false)
  })

  it("keeps its tone and speed, within their range", () => {
    command("tone", { bass: 4, treble: -20, stream: 1 })
    webPlayer.setSpeed(1, { rate: 5, keepPitch: false })
    expect(webPlayer.stream(1)).toMatchObject({
      bass: 4,
      treble: -10,
      rate: 3,
      keepPitch: false,
    })
    const kept = JSON.parse(
      localStorage.getItem("breezone.player.stream.1") ?? "{}"
    )
    expect(kept).toMatchObject({ track: 2, bass: 4, rate: 3 })
  })
})

describe("a title sent ahead", () => {
  it("starts on the point of the other stream, where it is due", () => {
    vi.useFakeTimers()
    const at = new Map<HTMLMediaElement, number>()
    Object.defineProperty(HTMLMediaElement.prototype, "currentTime", {
      configurable: true,
      get() {
        return at.get(this) ?? 0
      },
      set(v: number) {
        at.set(this, v)
      },
    })
    HTMLMediaElement.prototype.load = () => {}
    command("play_url", { ...song("uptown"), stream: 0, rate: 100 })
    command("play_url", {
      ...song("celebration"),
      stream: 1,
      start_ms: 32_900,
      rate: 100,
      sync_stream: 0,
      sync_at_ms: 60_800,
      fade_ms: 4000,
      volume: 80,
      other_volume: 0,
    })
    expect(webPlayer.stream(1)).toMatchObject({ track: 1, playing: false })
    const el = (title: string) =>
      [...at.keys()].find((e) => e.src.includes(title))!
    at.set(el("uptown"), 50)
    vi.advanceTimersByTime(200)
    expect(webPlayer.stream(1).playing).toBe(false)
    // A is a little past the point when seen: B starts that much further in, and further by the
    // time it takes to sound.
    at.set(el("uptown"), 60.9)
    vi.advanceTimersByTime(40)
    expect(webPlayer.stream(1).playing).toBe(true)
    expect(el("celebration").currentTime).toBeCloseTo(33.04, 3)
    expect([webPlayer.stream(1).volume, webPlayer.stream(0).volume]).toEqual([
      80, 0,
    ])
    command("set", { rate: 104, stream: 1 })
    expect(webPlayer.stream(1).rate).toBe(1.04)
    vi.useRealTimers()
  })
})
