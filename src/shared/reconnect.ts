// Helpers that keep the phone pages working on a flaky party Wi-Fi.

/** Wait before reconnect attempt `n` (0-based): 1 s, 2 s, 4 s … at most 15 s. */
export function backoffDelay(attempt: number): number {
  return Math.min(15_000, 1000 * 2 ** Math.max(0, attempt))
}

/**
 * Calls `cb` when the phone is back: network online again or the page
 * visible again (phones pause pages in the background). Returns a stop function.
 */
export function onWake(cb: () => void): () => void {
  const visible = () => {
    if (document.visibilityState === 'visible') cb()
  }
  addEventListener('online', cb)
  document.addEventListener('visibilitychange', visible)
  return () => {
    removeEventListener('online', cb)
    document.removeEventListener('visibilitychange', visible)
  }
}

/** Last value of something, kept on the phone to show while offline. */
export function remember<T>(key: string, value: T): void {
  try {
    localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Storage full or disabled: the page just shows nothing while offline.
  }
}

export function recall<T>(key: string): T | null {
  try {
    const v = localStorage.getItem(key)
    return v ? (JSON.parse(v) as T) : null
  } catch {
    return null
  }
}

/**
 * Registers the service worker that caches the page shell, so the page
 * opens again without the network. Browsers allow it only on https or
 * localhost; on a plain LAN address this does nothing.
 */
export function registerShellCache(): void {
  if (typeof navigator === 'undefined' || !('serviceWorker' in navigator) || !isSecureContext) return
  navigator.serviceWorker.register('/sw.js').catch(() => undefined)
}
