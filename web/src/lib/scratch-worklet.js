/* global AudioWorkletProcessor, registerProcessor, sampleRate */
// The voice of a record under the hand: it reads the title, decoded, at the speed and in the
// direction the hand moves it (towards where it is held, smoothly), or on its own at a speed once
// let go, for the time the element takes to go there. A file of its own, served with the app:
// the page only runs its own scripts (script-src 'self'), so a worklet made from a blob is refused.

/** How fast the record catches the hand up (s): short enough to follow it, long enough not to
 * crackle. */
const FOLLOW_S = 0.03

class Scratch extends AudioWorkletProcessor {
  constructor() {
    super()
    this.data = null
    this.ratio = 1
    this.pos = 0
    this.target = 0
    this.vel = 0
    this.run = null
    this.blocks = 0
    this.port.onmessage = (e) => {
      const m = e.data
      if (m.data) {
        this.data = m.data
        this.src = m.rate
        this.ratio = m.rate / sampleRate
      }
      if (m.start !== undefined) {
        this.pos = this.target = m.start * this.src
        this.vel = 0
        this.run = null
      }
      if (m.target !== undefined) this.target = m.target * this.src
      if (m.run !== undefined) this.run = m.run
    }
  }
  process(_, outputs) {
    const out = outputs[0]
    const d = this.data
    const n = out[0].length
    for (let k = 0; k < n; k++) {
      let v = 0
      if (d) {
        const want =
          this.run !== null
            ? this.run * this.ratio
            : (this.target - this.pos) / (FOLLOW_S * sampleRate)
        this.vel += (want - this.vel) * 0.01
        if (this.vel > 6 * this.ratio) this.vel = 6 * this.ratio
        if (this.vel < -6 * this.ratio) this.vel = -6 * this.ratio
        this.pos += this.vel
        const i = Math.floor(this.pos)
        if (i >= 0 && i + 1 < d.length)
          v = d[i] + (d[i + 1] - d[i]) * (this.pos - i)
      }
      for (const ch of out) ch[k] = v
    }
    if (++this.blocks % 8 === 0)
      this.port.postMessage(this.pos / (this.src || sampleRate))
    return true
  }
}
registerProcessor("breezone-scratch", Scratch)
