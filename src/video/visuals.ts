// Generated visuals for screens without a music video. Everything is a
// function of song position and beat grid only (no randomness), so screens
// on several computers that share one canvas show the same picture.
import type { ShowFrame } from '../shared/types'
import { beatPulse, positionNow } from './sync'

const rgb = (c: readonly number[], k = 1, a = 1) =>
  `rgba(${c.map((v) => Math.round(Math.min(1, v * k) * 255)).join(',')},${a})`

/** Mixes the show colour with a hue shift so visuals are never grey. */
function tint(color: readonly number[], shift: number): number[] {
  const base = color.some((v) => v > 0.05) ? color : [0.55, 0.2, 0.9]
  return base.map((v, i) => 0.5 * v + 0.5 * (0.5 + 0.5 * Math.sin(shift + (i * 2 * Math.PI) / 3)))
}

export function drawVisuals(ctx: CanvasRenderingContext2D, w: number, h: number, f: ShowFrame, serverNowMs: number) {
  const lead = f.decks[0]
  ctx.globalCompositeOperation = 'source-over'
  ctx.fillStyle = '#000'
  ctx.fillRect(0, 0, w, h)
  if (!lead) return
  const pos = positionNow(lead, f.atMs, serverNowMs, f.playing)
  const pulse = beatPulse(lead, pos)
  const energy = lead.energy
  const section = lead.section ?? 'verse'
  const beat = lead.bpm ? (pos * lead.bpm) / 60 : pos * 2
  const a = tint(f.color, beat * 0.05)
  const b = tint(f.color, beat * 0.05 + 2)

  // Background glow.
  const g = ctx.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, Math.max(w, h) * 0.7)
  g.addColorStop(0, rgb(a, 0.25 + 0.35 * energy))
  g.addColorStop(1, rgb(b, 0.08))
  ctx.fillStyle = g
  ctx.fillRect(0, 0, w, h)
  ctx.globalCompositeOperation = 'lighter'

  if (section === 'intro' || section === 'outro' || section === 'break') {
    // Slow waves.
    for (let i = 0; i < 5; i++) {
      ctx.beginPath()
      for (let x = 0; x <= w; x += w / 64) {
        const y = h / 2 + Math.sin(x / w * 6 + beat * 0.25 + i) * h * (0.08 + 0.04 * i) * (0.6 + energy)
        if (x === 0) ctx.moveTo(x, y)
        else ctx.lineTo(x, y)
      }
      ctx.strokeStyle = rgb(i % 2 ? a : b, 0.8, 0.5)
      ctx.lineWidth = h * 0.01
      ctx.stroke()
    }
    return
  }

  // Rings expanding from the centre on every beat.
  const ringCount = section === 'chorus' ? 4 : 2
  for (let i = 0; i < ringCount; i++) {
    const age = (1 - pulse + i) / ringCount
    const r = age * Math.hypot(w, h) * 0.6
    ctx.beginPath()
    ctx.arc(w / 2, h / 2, r, 0, Math.PI * 2)
    ctx.strokeStyle = rgb(i % 2 ? a : b, 1, (1 - age) * (0.4 + 0.6 * energy))
    ctx.lineWidth = Math.max(4, h * 0.03 * (1 - age))
    ctx.stroke()
  }

  if (section === 'chorus') {
    // Rotating rays across the whole canvas (they continue over a video wall).
    const rays = 12
    ctx.save()
    ctx.translate(w / 2, h / 2)
    ctx.rotate(beat * 0.08)
    for (let i = 0; i < rays; i++) {
      ctx.rotate((Math.PI * 2) / rays)
      ctx.fillStyle = rgb(i % 2 ? a : b, 1, 0.12 + 0.25 * pulse)
      ctx.beginPath()
      ctx.moveTo(0, 0)
      ctx.lineTo(Math.hypot(w, h), -h * 0.04)
      ctx.lineTo(Math.hypot(w, h), h * 0.04)
      ctx.fill()
    }
    ctx.restore()
  }

  // Energy bars along the bottom.
  const bars = 32
  for (let i = 0; i < bars; i++) {
    const v = energy * (0.5 + 0.5 * Math.sin(i * 0.7 + beat * Math.PI)) * (0.6 + 0.4 * pulse)
    ctx.fillStyle = rgb(i % 2 ? a : b, 1, 0.6)
    ctx.fillRect((i * w) / bars + 2, h - v * h * 0.35, w / bars - 4, v * h * 0.35)
  }
}
