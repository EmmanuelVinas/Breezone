import { beforeAll, describe, expect, it } from "vitest"
import { deckShare, localDecks } from "@/lib/local-deck"

const song = (title: string) => ({
  url: `/media/folder/sig/ambiance/${title}.mp3`,
  title,
})
const titles = (id: number) => localDecks.view(id).queue.map((s) => s.title)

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

describe("a deck played in the browser", () => {
  it("plays what is added when it played nothing, then queues", () => {
    localDecks.setOn(1, true)
    localDecks.add(1, [song("a"), song("b")])
    expect(localDecks.view(1)).toMatchObject({ track: 1, playing: true })
    localDecks.add(1, [song("c")])
    expect(titles(1)).toEqual(["a", "b", "c"])
    expect(localDecks.view(1).track).toBe(1)
    localDecks.next(1)
    expect(localDecks.view(1).track).toBe(2)
  })

  it("keeps the title playing through inserts, moves and removals", () => {
    localDecks.playNow(2, [song("a"), song("b"), song("c")])
    localDecks.playTrack(2, 2)
    localDecks.insert(2, [song("x")], 1)
    expect(titles(2)).toEqual(["x", "a", "b", "c"])
    expect(localDecks.view(2).track).toBe(3)
    // "c" before "b": the title playing moves down one.
    localDecks.move(2, 4, 3)
    expect(titles(2)).toEqual(["x", "a", "c", "b"])
    expect(localDecks.view(2).track).toBe(4)
    localDecks.remove(2, 1)
    expect(titles(2)).toEqual(["a", "c", "b"])
    expect(localDecks.view(2).track).toBe(3)
    localDecks.remove(2, 3)
    expect(localDecks.view(2)).toMatchObject({ track: null, playing: false })
    localDecks.clear(2)
    expect(titles(2)).toEqual([])
  })

  it("is kept in the browser, and no longer plays once given back to speakers", () => {
    localDecks.setOn(3, true)
    localDecks.add(3, [song("a")])
    const kept = JSON.parse(
      localStorage.getItem("breezone.local-deck.3") ?? "{}"
    )
    expect(kept).toMatchObject({ on: true, track: 1 })
    localDecks.setOn(3, false)
    expect(localDecks.view(3)).toMatchObject({ on: false, playing: false })
    expect(titles(3)).toEqual(["a"])
  })

  it("keeps its speed and tone, within their range, through the next title", () => {
    localDecks.setSpeed(4, { rate: 3 })
    localDecks.setSpeed(4, { keepPitch: false })
    localDecks.setTone(4, { bass: 4, treble: -20 })
    expect(localDecks.view(4)).toMatchObject({
      rate: 1.5,
      keepPitch: false,
      bass: 4,
      treble: -10,
    })
    localDecks.playNow(4, [song("a"), song("b")])
    localDecks.next(4)
    expect(
      JSON.parse(localStorage.getItem("breezone.local-deck.4") ?? "{}")
    ).toMatchObject({ rate: 1.5, keepPitch: false, bass: 4, treble: -10 })
  })

  it("mixes as the table does: full until the middle of the crossfader", () => {
    expect([
      deckShare(0, 0),
      deckShare(0, 50),
      deckShare(0, 75),
      deckShare(0, 100),
    ]).toEqual([1, 1, 0.5, 0])
    expect([deckShare(1, 0), deckShare(1, 25), deckShare(1, 100)]).toEqual([
      0, 0.5, 1,
    ])
  })
})
