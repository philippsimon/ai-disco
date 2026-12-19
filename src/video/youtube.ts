// YouTube songs on the screens (#183): the official embedded player, muted
// (the sound comes from the DJ's computer), steered with the IFrame API's
// postMessage commands and kept in step with the song's position.

export const YT_EMBED_ORIGIN = 'https://www.youtube-nocookie.com'

/** Embed URL that starts muted, without controls, at `start` seconds. */
export function embedUrl(videoId: string, start: number, origin: string): string {
  const q = new URLSearchParams({
    autoplay: '1',
    mute: '1',
    controls: '0',
    disablekb: '1',
    fs: '0',
    playsinline: '1',
    rel: '0',
    iv_load_policy: '3',
    enablejsapi: '1',
    start: String(Math.max(0, Math.floor(start))),
    origin,
  })
  return `${YT_EMBED_ORIGIN}/embed/${encodeURIComponent(videoId)}?${q}`
}

/** A command for the embedded player. */
export function command(func: string, args: unknown[] = []): string {
  return JSON.stringify({ event: 'command', func, args })
}

/** Asks the player to report its state (infoDelivery messages). */
export const listening = (id: string) => JSON.stringify({ event: 'listening', id, channel: 'widget' })

/** The video time an infoDelivery message reports, if any. */
export function reportedTime(data: unknown): number | null {
  let d = data
  if (typeof d === 'string') {
    try {
      d = JSON.parse(d)
    } catch {
      return null
    }
  }
  if (!d || typeof d !== 'object') return null
  const m = d as { event?: string; info?: { currentTime?: unknown } }
  if (m.event !== 'infoDelivery' || typeof m.info?.currentTime !== 'number') return null
  return m.info.currentTime
}

/**
 * Seek target when the embedded video drifted from the song; the player
 * only knows coarse speeds, so small drift is left alone.
 */
export function seekTo(videoTime: number | undefined, target: number): number | null {
  if (videoTime === undefined) return null
  return Math.abs(target - videoTime) > 1 ? target : null
}
