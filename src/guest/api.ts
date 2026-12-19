// Client for the engine's public guest API (crates/engine/src/remote/server.rs).
import type { GuestQueue, GuestVotes, GuestWish, Reaction, SongPick, WishKind } from '../shared/types'
import { isLocale, type Locale } from '../shared/i18n/core'

const GUEST_KEY = 'ai-disco-guest-id'

/** Kiosk mode (`?kiosk=1`): a shared computer at the party, one guest after the other. */
const KIOSK_KEY = 'ai-disco-kiosk'

/** Kiosk options from the link; an app installed on a tablet's home screen
 * starts without them, so they are remembered on the device. */
function kioskParams(): URLSearchParams {
  const params = new URLSearchParams(location.search)
  if (params.has('kiosk')) {
    localStorage.setItem(KIOSK_KEY, params.toString())
    return params
  }
  const standalone = typeof matchMedia === 'function' && matchMedia('(display-mode: standalone)').matches
  const saved = localStorage.getItem(KIOSK_KEY)
  return standalone && saved ? new URLSearchParams(saved) : params
}

const params = kioskParams()
export const kiosk = params.has('kiosk')

/** Kiosk: languages offered on the start screen (`langs=de,en`); empty = no start screen. */
export const kioskLangs: Locale[] = (params.get('langs') ?? '').split(',').filter(isLocale)

/** Kiosk: the next guest starts with a fresh id, so earlier wishes do not count for them. */
export function newGuest(): void {
  localStorage.removeItem(GUEST_KEY)
}

/** Random id that groups this device's wishes. Not a secret. */
export function guestId(): string {
  let id = localStorage.getItem(GUEST_KEY)
  if (!id) {
    id = Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, '0')).join('')
    localStorage.setItem(GUEST_KEY, id)
  }
  return id
}

export async function queue(): Promise<GuestQueue> {
  const r = await fetch('/api/guest/queue')
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

export async function myWishes(): Promise<GuestWish[]> {
  const r = await fetch(`/api/guest/wishes?guest=${encodeURIComponent(guestId())}`)
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

export async function wish(
  kind: WishKind,
  text: string,
  name: string,
  dedication = '',
  pick: SongPick | null = null,
): Promise<void> {
  const r = await fetch('/api/guest/wishes', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ guest: guestId(), kind, text, name, dedication, pick }),
  })
  if (!r.ok) throw new Error(await r.text())
}

export async function votes(): Promise<GuestVotes> {
  const r = await fetch(`/api/guest/votes?guest=${encodeURIComponent(guestId())}`)
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

export async function vote(trackId: string, up: boolean): Promise<void> {
  const r = await fetch('/api/guest/votes', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ guest: guestId(), trackId, up }),
  })
  if (!r.ok) throw new Error(await r.text())
}

export async function react(kind: Reaction): Promise<void> {
  const r = await fetch('/api/guest/react', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ guest: guestId(), kind }),
  })
  if (!r.ok) throw new Error(await r.text())
}

/** Song suggestions for a wish: library first, then YouTube or the iTunes catalogue. */
export async function search(q: string, signal?: AbortSignal): Promise<SongPick[]> {
  const r = await fetch(`/api/guest/search?q=${encodeURIComponent(q)}`, { signal })
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

/** Kiosk: sends the cart of song wishes at once. */
export async function sendCart(items: { text: string; pick: SongPick | null; dedication: string }[], name: string): Promise<void> {
  const guest = guestId()
  const r = await fetch('/api/guest/cart', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(items.map((i) => ({ guest, kind: 'song', name, ...i }))),
  })
  if (!r.ok) throw new Error(await r.text())
}
