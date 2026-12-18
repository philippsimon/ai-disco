// Webcam crowd mood, measured in this window. Only two numbers per sample
// leave this file (movement, spread); frames are never stored or sent.

/** Movement between two grayscale frames of the same size (values 0..255). */
export function motionStats(
  prev: Uint8ClampedArray,
  cur: Uint8ClampedArray,
  width: number,
  height: number,
  cols = 8,
  rows = 6,
): { movement: number; spread: number } {
  const cells = new Float64Array(cols * rows)
  const counts = new Uint32Array(cols * rows)
  let total = 0
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = y * width + x
      const d = Math.abs((cur[i] ?? 0) - (prev[i] ?? 0)) / 255
      total += d
      const c = Math.floor((y * rows) / height) * cols + Math.floor((x * cols) / width)
      cells[c] = (cells[c] ?? 0) + d
      counts[c] = (counts[c] ?? 0) + 1
    }
  }
  let moving = 0
  cells.forEach((sum, c) => {
    if (sum / Math.max(1, counts[c] ?? 1) > 0.04) moving++
  })
  return { movement: total / (width * height), spread: moving / (cols * rows) }
}

/** RGBA pixels to grayscale. */
export function toGray(rgba: Uint8ClampedArray): Uint8ClampedArray {
  const out = new Uint8ClampedArray(rgba.length / 4)
  for (let i = 0; i < out.length; i++) {
    out[i] = 0.299 * (rgba[i * 4] ?? 0) + 0.587 * (rgba[i * 4 + 1] ?? 0) + 0.114 * (rgba[i * 4 + 2] ?? 0)
  }
  return out
}

const W = 64
const H = 48

/** Reads the camera twice a second and reports movement numbers. */
export class CrowdCamera {
  private stream: MediaStream | null = null
  private timer: ReturnType<typeof setInterval> | undefined
  private prev: Uint8ClampedArray | null = null

  constructor(private readonly onSample: (s: { movement: number; spread: number }) => void) {}

  get running(): boolean {
    return this.stream !== null
  }

  async start(): Promise<void> {
    if (this.stream) return
    this.stream = await navigator.mediaDevices.getUserMedia({ video: { width: 320, height: 240 }, audio: false })
    const video = document.createElement('video')
    video.muted = true
    video.playsInline = true
    video.srcObject = this.stream
    await video.play()
    const canvas = document.createElement('canvas')
    canvas.width = W
    canvas.height = H
    const ctx = canvas.getContext('2d', { willReadFrequently: true })
    this.timer = setInterval(() => {
      if (!ctx) return
      ctx.drawImage(video, 0, 0, W, H)
      const gray = toGray(ctx.getImageData(0, 0, W, H).data)
      if (this.prev) this.onSample(motionStats(this.prev, gray, W, H))
      this.prev = gray
    }, 500)
  }

  stop(): void {
    clearInterval(this.timer)
    this.stream?.getTracks().forEach((t) => t.stop())
    this.stream = null
    this.prev = null
  }
}
