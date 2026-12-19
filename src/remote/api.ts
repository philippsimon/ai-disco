// Client for the engine's remote API (crates/engine/src/remote/server.rs).
import type { LiveFx, PlayerState, Transition, Wish } from '../shared/types'

const TOKEN_KEY = 'ai-disco-dj-token'

export class Unauthorized extends Error {}

export const getToken = () => localStorage.getItem(TOKEN_KEY)
export const clearToken = () => localStorage.removeItem(TOKEN_KEY)

export interface ServerInfo {
  name: string
  version: string
  passwordSet: boolean
}

export async function serverInfo(): Promise<ServerInfo> {
  return (await fetch('/api/info')).json()
}

export async function login(password: string): Promise<void> {
  const r = await fetch('/api/login', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ password }),
  })
  if (!r.ok) throw new Error(await r.text())
  const { token } = (await r.json()) as { token: string }
  localStorage.setItem(TOKEN_KEY, token)
}

async function call(path: string, body?: unknown): Promise<Response> {
  const r = await fetch(path, {
    method: body === undefined ? 'GET' : 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${getToken() ?? ''}` },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  if (r.status === 401) {
    clearToken()
    throw new Unauthorized('Login required')
  }
  if (!r.ok) throw new Error(await r.text())
  return r
}

export const state = async () => (await call('/api/state')).json() as Promise<PlayerState>
export const switchTo = (index: number, transition: Transition) => call('/api/switch', { index, transition })
export const next = (transition: Transition) => call('/api/next', { transition })
export const setPaused = (paused: boolean) => call('/api/pause', { paused })
/** Live light effects (blinder, strobe, colour, blackout). */
export const live = (fx: LiveFx) => call('/api/lights/live', fx)
export const liveState = async () => (await call('/api/lights/live')).json() as Promise<{ active: string[]; strobeAllowed: boolean }>
export const wishes = async () => (await call('/api/wishes')).json() as Promise<Wish[]>
/** Tempo to show per playlist song, by track id. */
export const tempos = async () => (await call('/api/tempos')).json() as Promise<Record<string, number>>
export const approveWish = (id: number) => call(`/api/wishes/${id}/approve`, {})
export const rejectWish = (id: number) => call(`/api/wishes/${id}/reject`, {})
export const decideDedication = (id: number, show: boolean) => call(`/api/wishes/${id}/dedication`, { show })

/** Live player state; reconnects after network drops. Returns a stop function. */
export function subscribe(onState: (s: PlayerState) => void, onUnauthorized: () => void): () => void {
  let ws: WebSocket | null = null
  let stopped = false
  let retry: ReturnType<typeof setTimeout> | undefined
  const connect = () => {
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    ws = new WebSocket(`${proto}://${location.host}/api/ws?token=${encodeURIComponent(getToken() ?? '')}`)
    ws.onmessage = (e) => onState(JSON.parse(e.data as string) as PlayerState)
    ws.onclose = async () => {
      if (stopped) return
      // A closed socket right after connecting usually means the token expired.
      const r = await fetch('/api/state', { headers: { Authorization: `Bearer ${getToken() ?? ''}` } }).catch(() => null)
      if (r?.status === 401) {
        clearToken()
        onUnauthorized()
        return
      }
      retry = setTimeout(connect, 2000)
    }
  }
  connect()
  return () => {
    stopped = true
    clearTimeout(retry)
    ws?.close()
  }
}
