#!/usr/bin/env node
// Generates the tour video's background music: a calm, easy-listening piece
// with electric piano (FM), bass, brushes and a soft melody, mixed through a
// small reverb. Everything is synthesized here, seeded, so the result is the
// same on every run and there is no third-party audio (no licence questions).
// Usage: node scripts/site/music.mjs <seconds> <out.wav>
import { writeFileSync } from 'node:fs'

const RATE = 44100
const BPM = 78
const BEAT = 60 / BPM
const BAR = 4 * BEAT

// Seeded PRNG (mulberry32) for humanized timing and velocity.
let seed = 0x5eed
function rand() {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const jitter = (amount) => (rand() * 2 - 1) * amount

const midi = (n) => 440 * 2 ** ((n - 69) / 12)

// Fmaj9 - Dm9 - Gm9 - C13sus, rootless voicings in the middle register.
const progression = [
  { root: 41, voicing: [57, 60, 64, 67] }, // F:  A C E G
  { root: 38, voicing: [53, 57, 60, 64] }, // Dm: F A C E
  { root: 43, voicing: [53, 57, 58, 62] }, // Gm: F A Bb D
  { root: 36, voicing: [52, 57, 58, 62] }, // C:  E A Bb D
]

// Melody per 4-bar phrase: [beat offset in the phrase, midi note, length in beats].
const phrases = [
  [[0, 72, 1.5], [1.5, 74, 0.5], [2, 76, 2], [4, 74, 1], [5, 72, 1], [6, 69, 2], [8, 70, 1.5], [9.5, 72, 0.5], [10, 74, 2], [12, 72, 3]],
  [[0, 76, 1], [1, 77, 1], [2, 79, 2], [4, 77, 1.5], [5.5, 76, 0.5], [6, 74, 2], [8, 74, 1], [9, 72, 1], [10, 70, 2], [12, 69, 2], [14, 67, 2]],
  [[0.5, 69, 0.5], [1, 72, 1], [2, 74, 1], [3, 76, 1], [4, 74, 2], [6, 72, 2], [8, 70, 1], [9, 69, 1], [10, 67, 2], [12, 65, 4]],
]

const secs = Number(process.argv[2] ?? 90)
const out = process.argv[3] ?? 'music.wav'
const bars = Math.ceil(secs / BAR) + 1
const length = Math.ceil((bars * BAR + 4) * RATE)
const L = new Float32Array(length)
const R = new Float32Array(length)

function add(start, samples, gain, pan) {
  const i0 = Math.max(0, Math.round(start * RATE))
  const gl = gain * Math.cos((pan + 1) * Math.PI / 4)
  const gr = gain * Math.sin((pan + 1) * Math.PI / 4)
  for (let i = 0; i < samples.length && i0 + i < length; i++) {
    L[i0 + i] += samples[i] * gl
    R[i0 + i] += samples[i] * gr
  }
}

// Electric piano: two-operator FM with a decaying index, plus a faint bell tine.
function epiano(freq, dur, vel) {
  const n = Math.floor((dur + 1.2) * RATE)
  const s = new Float32Array(n)
  for (let i = 0; i < n; i++) {
    const t = i / RATE
    const release = t > dur ? Math.exp(-(t - dur) * 6) : 1
    const amp = Math.min(1, t / 0.004) * Math.exp(-t * 1.1) * release
    const index = 0.4 + 1.8 * vel * Math.exp(-t * 4)
    const mod = Math.sin(2 * Math.PI * freq * t) * index
    const tine = 0.06 * vel * Math.exp(-t * 9) * Math.sin(2 * Math.PI * freq * 14 * t)
    s[i] = (Math.sin(2 * Math.PI * freq * t + mod) + tine) * amp * vel
  }
  return s
}

// Mellow melody voice: sine with a soft second partial and slow vibrato.
function lead(freq, dur, vel) {
  const n = Math.floor((dur + 0.6) * RATE)
  const s = new Float32Array(n)
  let phase = 0
  for (let i = 0; i < n; i++) {
    const t = i / RATE
    const vib = 1 + 0.004 * Math.sin(2 * Math.PI * 5 * t) * Math.min(1, t / 0.4)
    phase += (2 * Math.PI * freq * vib) / RATE
    const env = Math.min(1, t / 0.06) * (t > dur ? Math.exp(-(t - dur) * 8) : Math.exp(-t * 0.5))
    s[i] = (Math.sin(phase) + 0.25 * Math.sin(2 * phase) + 0.08 * Math.sin(3 * phase)) * env * vel
  }
  return s
}

// Bass: plucked, round, a little second harmonic.
function bass(freq, dur, vel) {
  const n = Math.floor((dur + 0.3) * RATE)
  const s = new Float32Array(n)
  for (let i = 0; i < n; i++) {
    const t = i / RATE
    const env = Math.min(1, t / 0.008) * Math.exp(-t * 2.2) * (t > dur ? Math.exp(-(t - dur) * 15) : 1)
    const p = 2 * Math.PI * freq * t
    s[i] = (Math.sin(p) + 0.35 * Math.sin(2 * p) * Math.exp(-t * 6) + 0.1 * Math.sin(3 * p) * Math.exp(-t * 10)) * env * vel
  }
  return s
}

// Brush: band-limited noise with a soft swell or a short tap.
function brush(dur, attack, vel, bright) {
  const n = Math.floor(dur * RATE)
  const s = new Float32Array(n)
  let lp = 0
  let hp = 0
  for (let i = 0; i < n; i++) {
    const t = i / RATE
    const noise = rand() * 2 - 1
    lp += (noise - lp) * bright
    const band = lp - hp
    hp += (lp - hp) * 0.02
    const env = Math.min(1, t / attack) * Math.exp(-Math.max(0, t - attack) * (6 / dur))
    s[i] = band * env * vel
  }
  return s
}

// Soft kick: short sine with a falling pitch.
function kick(vel) {
  const n = Math.floor(0.35 * RATE)
  const s = new Float32Array(n)
  let phase = 0
  for (let i = 0; i < n; i++) {
    const t = i / RATE
    phase += (2 * Math.PI * (48 + 50 * Math.exp(-t * 30))) / RATE
    s[i] = Math.sin(phase) * Math.exp(-t * 11) * vel
  }
  return s
}

for (let bar = 0; bar < bars; bar++) {
  const t0 = bar * BAR
  const chord = progression[bar % progression.length]
  const intro = bar < 2 // piano and bass only at first
  const ending = bar === bars - 1

  // Piano comping: chord on 1, a lighter push on the "and" of 2.
  const hits = ending ? [[0, 4]] : [[0, 1.4], [1.5, 2.3]]
  for (const [beat, len] of hits) {
    const vel = (beat === 0 ? 0.55 : 0.4) + jitter(0.05)
    chord.voicing.forEach((note, k) => {
      const strum = k * 0.012 + jitter(0.006)
      add(t0 + beat * BEAT + strum, epiano(midi(note), len * BEAT, vel), 0.16, -0.25 + k * 0.08)
    })
  }

  // Bass: root on 1, fifth on 3, a passing note on the "and" of 4.
  const root = chord.root
  const bassNotes = ending ? [[0, root, 4]] : [[0, root, 1.8], [2, root + 7, 1.3], [3.5, root + 10, 0.45]]
  for (const [beat, note, len] of bassNotes) {
    add(t0 + beat * BEAT + jitter(0.008), bass(midi(note), len * BEAT, 0.8 + jitter(0.08)), 0.32, 0)
  }

  if (!intro && !ending) {
    for (let beat = 0; beat < 4; beat++) {
      const at = t0 + beat * BEAT
      if (beat % 2 === 0) add(at + jitter(0.005), kick(0.7 + jitter(0.05)), 0.35, 0)
      else add(at + jitter(0.01), brush(0.35, 0.02, 0.5 + jitter(0.08), 0.15), 0.18, 0.15)
      // Brush swirl on every eighth, quieter on the off-beats.
      add(at + jitter(0.01), brush(BEAT * 0.9, 0.1, 0.16 + jitter(0.04), 0.12), 0.14, -0.35)
      add(at + BEAT / 2 + jitter(0.012), brush(0.1, 0.004, 0.1 + jitter(0.03), 0.25), 0.1, 0.4)
    }
  }

  // Melody: one phrase every four bars, after the intro.
  if (bar >= 2 && (bar - 2) % 4 === 0 && bar + 4 < bars) {
    const phrase = phrases[((bar - 2) / 4) % phrases.length]
    for (const [beat, note, len] of phrase) {
      add(t0 + beat * BEAT + jitter(0.015), lead(midi(note), len * BEAT * 0.95, 0.6 + jitter(0.08)), 0.11, 0.2)
    }
  }
}

// Reverb: Schroeder style, four combs and two all-passes per channel.
function reverb(input, offset) {
  const combs = [1557, 1617, 1491, 1422].map((d) => ({ buf: new Float32Array(d + offset), i: 0, store: 0 }))
  const passes = [556, 441].map((d) => ({ buf: new Float32Array(d + offset), i: 0 }))
  const outBuf = new Float32Array(input.length)
  for (let n = 0; n < input.length; n++) {
    let sum = 0
    for (const c of combs) {
      const y = c.buf[c.i]
      c.store = y * 0.75 + c.store * 0.25 // damping
      c.buf[c.i] = input[n] * 0.5 + c.store * 0.82
      c.i = (c.i + 1) % c.buf.length
      sum += y
    }
    let y = sum / 4
    for (const a of passes) {
      const b = a.buf[a.i]
      a.buf[a.i] = y + b * 0.5
      y = b - y * 0.5
      a.i = (a.i + 1) % a.buf.length
    }
    outBuf[n] = y
  }
  return outBuf
}
const wetL = reverb(L, 0)
const wetR = reverb(R, 23)

// Mix, gentle soft clip, 16-bit stereo WAV.
const total = Math.min(length, Math.ceil((secs + 2) * RATE))
let peak = 0
for (let i = 0; i < total; i++) peak = Math.max(peak, Math.abs(L[i] + wetL[i] * 0.3), Math.abs(R[i] + wetR[i] * 0.3))
const gain = 0.7 / (peak || 1)
const wav = Buffer.alloc(44 + total * 4)
wav.write('RIFF', 0)
wav.writeUInt32LE(36 + total * 4, 4)
wav.write('WAVEfmt ', 8)
wav.writeUInt32LE(16, 16)
wav.writeUInt16LE(1, 20)
wav.writeUInt16LE(2, 22)
wav.writeUInt32LE(RATE, 24)
wav.writeUInt32LE(RATE * 4, 28)
wav.writeUInt16LE(4, 32)
wav.writeUInt16LE(16, 34)
wav.write('data', 36)
wav.writeUInt32LE(total * 4, 40)
for (let i = 0; i < total; i++) {
  const l = Math.tanh((L[i] + wetL[i] * 0.3) * gain)
  const r = Math.tanh((R[i] + wetR[i] * 0.3) * gain)
  wav.writeInt16LE(Math.round(l * 32767), 44 + i * 4)
  wav.writeInt16LE(Math.round(r * 32767), 46 + i * 4)
}
writeFileSync(out, wav)
console.log(`music ${out} (${secs}s, ${BPM} BPM)`)
