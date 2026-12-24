// All sound is made here, from oscillators and noise. Calm drifts, crisis pulses, a launch only ticks, a detonation is four seconds of nothing.
import { G } from '../state'
import { $ } from './dom'
type Mood = 'calm' | 'crisis' | 'launch' | 'off'
export class Sound {
  private c: AudioContext | null = null
  private main!: GainNode
  private music!: GainNode
  private fx!: GainNode
  private wet!: GainNode
  mood: Mood = 'off'
  private next = 0
  private step = 0
  private quiet = 0
  private seed = 5
  private noise!: AudioBuffer
  lost = new Set<string>()
  private radio = 0
  /** browsers only allow sound after a click */
  wake() {
    if (this.c) {
      void this.c.resume()
      return
    }
    try {
      const c = (this.c = new AudioContext())
      this.main = c.createGain()
      this.music = c.createGain()
      this.fx = c.createGain()
      this.wet = c.createGain()
      const comp = c.createDynamicsCompressor()
      this.music.connect(this.main)
      this.fx.connect(this.main)
      this.main.connect(comp).connect(c.destination)
      const n = c.sampleRate * 2
      this.noise = c.createBuffer(1, n, c.sampleRate)
      const d = this.noise.getChannelData(0)
      for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1
      const rv = c.createConvolver()
      const ir = c.createBuffer(2, c.sampleRate * 3.2, c.sampleRate)
      for (let ch = 0; ch < 2; ch++) {
        const x = ir.getChannelData(ch)
        for (let i = 0; i < x.length; i++) x[i] = (Math.random() * 2 - 1) * (1 - i / x.length) ** 3.2
      }
      rv.buffer = ir
      this.wet.gain.value = 0.7
      this.wet.connect(rv).connect(this.main)
      this.levels()
      this.next = c.currentTime + 0.1
      setInterval(() => this.run(), 90)
    } catch {
      this.c = null
    }
  }
  levels() {
    if (!this.c) return
    const t = this.c.currentTime
    this.music.gain.setTargetAtTime(G.set.music * 0.55, t, 0.2)
    this.fx.gain.setTargetAtTime(G.set.sound * 0.8, t, 0.05)
    this.main.gain.setTargetAtTime(1, t, 0.05)
  }
  private r() {
    this.seed = (this.seed * 16807) % 2147483647
    return this.seed / 2147483647
  }
  private tone(
    f: number,
    t: number,
    len: number,
    vol: number,
    o: {
      type?: OscillatorType
      to?: GainNode
      at?: number
      slide?: number
      wet?: number
      cut?: number
      pan?: number
    } = {},
  ) {
    const c = this.c!
    const x = c.createOscillator(),
      g = c.createGain()
    x.type = o.type ?? 'sine'
    x.frequency.setValueAtTime(f, t)
    if (o.slide) x.frequency.exponentialRampToValueAtTime(o.slide, t + len)
    const a = o.at ?? 0.01
    g.gain.setValueAtTime(0, t)
    g.gain.linearRampToValueAtTime(vol, t + a)
    g.gain.setValueAtTime(vol, t + Math.max(a, len * 0.35))
    g.gain.exponentialRampToValueAtTime(0.0001, t + len)
    let n: AudioNode = x
    if (o.cut) {
      const q = c.createBiquadFilter()
      q.type = 'lowpass'
      q.frequency.value = o.cut
      n.connect(q)
      n = q
    }
    n.connect(g)
    const p = c.createStereoPanner()
    p.pan.value = o.pan ?? 0
    g.connect(p).connect(o.to ?? this.fx)
    if (o.wet) {
      const w = c.createGain()
      w.gain.value = o.wet
      g.connect(w).connect(this.wet)
    }
    x.start(t)
    x.stop(t + len + 0.05)
  }
  private hiss(t: number, len: number, vol: number, f: number, q = 1, to: AudioNode = this.fx) {
    const c = this.c!
    const s = c.createBufferSource()
    s.buffer = this.noise
    s.loop = true
    const b = c.createBiquadFilter()
    b.type = 'bandpass'
    b.frequency.value = f
    b.Q.value = q
    const g = c.createGain()
    g.gain.setValueAtTime(0, t)
    g.gain.linearRampToValueAtTime(vol, t + 0.01)
    g.gain.exponentialRampToValueAtTime(0.0001, t + len)
    s.connect(b).connect(g).connect(to)
    s.start(t, Math.random())
    s.stop(t + len)
  }
  /** the band is scheduled a little ahead of time */
  private run() {
    const c = this.c
    if (!c || c.state !== 'running') return
    const now = c.currentTime
    if (now < this.quiet || document.hidden || this.mood === 'off') {
      this.next = Math.max(this.next, now + 0.1)
      return
    }
    while (this.next < now + 0.35) {
      const t = this.next
      const k = this.step++
      if (this.mood === 'calm') {
        const beat = 1.05
        const chords = [
          [110, 164.8, 246.9, 329.6],
          [98, 146.8, 220, 293.7],
          [87.3, 130.8, 196, 329.6],
          [82.4, 123.5, 185, 293.7],
        ]
        const ch = chords[Math.floor(k / 8) % 4]
        if (k % 8 === 0)
          for (const [i, f] of ch.entries()) {
            this.tone(f, t, 9.8, 0.05, {
              type: 'triangle',
              at: 3,
              cut: 900,
              to: this.music,
              wet: 0.6,
              pan: (i - 1.5) * 0.35,
            })
            this.tone(f * 1.003, t, 9.8, 0.028, { type: 'sawtooth', at: 3.4, cut: 420, to: this.music, wet: 0.4 })
          }
        if (this.r() < 0.34)
          this.tone(ch[1 + Math.floor(this.r() * 3)] * (this.r() < 0.4 ? 4 : 2), t, 3.4, 0.035, {
            at: 0.03,
            to: this.music,
            wet: 1,
            pan: this.r() * 1.4 - 0.7,
          })
        if (this.r() < 0.07 && t > this.radio) {
          this.chatter(t)
          this.radio = t + 9
        }
        this.next += beat
      } else if (this.mood === 'crisis') {
        const beat = 0.46
        this.tone(k % 8 === 6 ? 58.3 : 55, t, 0.34, 0.15, { type: 'triangle', cut: 260, to: this.music })
        if (k % 2 === 1) this.hiss(t, 0.05, 0.035, 5200, 1.2, this.music)
        if (k % 16 === 0)
          this.tone(110, t, 7.2, 0.045, { type: 'sawtooth', at: 2.2, cut: 330, to: this.music, wet: 0.5 })
        if (k % 32 === 20) this.tone(233.1, t, 3.4, 0.03, { type: 'triangle', at: 1.3, to: this.music, wet: 0.8 })
        this.next += beat
      } else {
        this.hiss(t, 0.035, 0.22, 2600, 7)
        this.tone(k % 2 ? 1500 : 1900, t, 0.03, 0.05)
        this.next += 1
      }
    }
  }
  /** distant voices on a bad radio, with nothing in them to understand */
  private chatter(t: number) {
    let q = t
    this.hiss(t, 2.6, 0.012, 1700, 0.8, this.music)
    for (let i = 0; i < 9; i++) {
      const f = 160 + this.r() * 110
      const c = this.c!
      const o = c.createOscillator(),
        b = c.createBiquadFilter(),
        g = c.createGain()
      o.type = 'sawtooth'
      o.frequency.setValueAtTime(f, q)
      o.frequency.linearRampToValueAtTime(f * (0.82 + this.r() * 0.4), q + 0.16)
      b.type = 'bandpass'
      b.Q.value = 6
      b.frequency.setValueAtTime(700 + this.r() * 900, q)
      b.frequency.linearRampToValueAtTime(600 + this.r() * 1500, q + 0.14)
      const l = 0.09 + this.r() * 0.13
      g.gain.setValueAtTime(0, q)
      g.gain.linearRampToValueAtTime(0.022, q + 0.02)
      g.gain.linearRampToValueAtTime(0, q + l)
      o.connect(b).connect(g).connect(this.music)
      o.start(q)
      o.stop(q + l + 0.02)
      q += l + this.r() * 0.13
    }
  }
  set(m: Mood) {
    if (m === this.mood) return
    this.mood = m
    this.step = 0
    if (this.c) {
      const t = this.c.currentTime
      this.next = Math.max(t + 0.05, this.quiet)
      this.music.gain.cancelScheduledValues(t)
      this.music.gain.setTargetAtTime(m === 'launch' ? 0 : G.set.music * 0.55, t, m === 'launch' ? 0.08 : 0.8)
    }
  }
  /** every cue is also written on the screen */
  cue(
    k: 'click' | 'alert' | 'red' | 'ping' | 'sonar' | 'phone' | 'yes' | 'no' | 'staff' | 'hit' | 'boom' | 'tick',
    say?: string,
  ) {
    if (say && G.set.twins && !G.v?.warnings.length) {
      const e = $('#heard')
      e.textContent = say
      e.classList.add('on')
      clearTimeout(this.tw)
      this.tw = window.setTimeout(() => e.classList.remove('on'), 2600)
    }
    const c = this.c
    if (!c || c.state !== 'running') return
    const t = c.currentTime + 0.01
    if (t < this.quiet && k !== 'boom') return
    if (k === 'click') this.tone(720, t, 0.05, 0.05, { type: 'triangle' })
    else if (k === 'alert') {
      this.tone(587, t, 0.25, 0.09, { type: 'triangle', wet: 0.3 })
      this.tone(880, t + 0.1, 0.35, 0.07, { type: 'triangle', wet: 0.3 })
    } else if (k === 'red') {
      for (const d of [0, 0.16]) this.tone(392, t + d, 0.14, 0.13, { type: 'square', cut: 1500 })
    } else if (k === 'ping' || k === 'sonar')
      this.tone(k === 'ping' ? 1180 : 960, t, 1.7, 0.13, { at: 0.004, wet: 0.9, slide: k === 'ping' ? 1170 : 940 })
    else if (k === 'phone')
      for (const d of [0, 0.5]) {
        this.tone(440, t + d, 0.34, 0.06)
        this.tone(480, t + d, 0.34, 0.06)
      }
    else if (k === 'yes') {
      this.tone(523, t, 0.16, 0.08, { type: 'triangle' })
      this.tone(784, t + 0.1, 0.3, 0.08, { type: 'triangle' })
    } else if (k === 'no') this.tone(196, t, 0.24, 0.12, { type: 'triangle', slide: 150 })
    else if (k === 'hit') {
      this.hiss(t, 0.9, 0.2, 190, 0.7)
      this.tone(70, t, 0.6, 0.22, { slide: 34 })
    } else if (k === 'tick') this.hiss(t, 0.03, 0.2, 2600, 7)
    else if (k === 'boom') {
      this.music.gain.cancelScheduledValues(t)
      this.music.gain.setValueAtTime(0, t)
      this.fx.gain.cancelScheduledValues(t)
      this.fx.gain.setValueAtTime(0, t)
      this.quiet = t + 4
      setTimeout(() => {
        this.levels()
        if (this.c) this.tone(41, this.c.currentTime, 6, 0.14, { at: 1.5, wet: 0.8 })
      }, 4050)
    }
  }
  private tw = 0
  /** your own staff, speaking quietly */
  speak(s: string) {
    if (G.set.sound < 0.05 || !('speechSynthesis' in window)) return
    try {
      const u = new SpeechSynthesisUtterance(s)
      u.volume = G.set.sound * 0.45
      u.rate = 1.02
      u.pitch = 0.9
      speechSynthesis.cancel()
      speechSynthesis.speak(u)
    } catch {
      /* no voices here */
    }
  }
  hush() {
    try {
      speechSynthesis.cancel()
    } catch {
      /* fine */
    }
  }
  stream(): MediaStream | null {
    if (!this.c) return null
    const d = this.c.createMediaStreamDestination()
    this.main.connect(d)
    return d.stream
  }
}
export const sound = new Sound()
