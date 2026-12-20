// Fake engine for the website screenshots and the tour recordings: answers
// the app's Tauri commands and the remote's /api from site/demo/fixtures.json.
// With `live` (recordings) songs play on, lights move to the beat, a new
// playlist replaces the old one and the AI takes a moment to answer.
import { readJson } from './lib.mjs'

const fixtures = readJson('site/demo/fixtures.json')

// '@name' strings point at fixtures.refs.
export const resolve = (v) => (typeof v === 'string' && v.startsWith('@') ? fixtures.refs[v.slice(1)] : v)

/** Command answers for a scene: fixtures.ipc with the scene's overrides. */
export const ipcFor = (overrides = {}) =>
  Object.fromEntries(Object.entries({ ...fixtures.ipc, ...overrides }).map(([k, v]) => [k, resolve(v)]))

/**
 * Prepares a Playwright page (all its frames) for a scene: fake Tauri IPC,
 * logged-in remote, mocked /api and WebSocket.
 */
export async function mockEngine(page, scene, { live = false } = {}) {
  await page.addInitScript(installDemoEngine, { ipc: ipcFor(scene.ipc), live })
  if (scene.loggedIn !== false) await page.addInitScript(() => localStorage.setItem('ai-disco-dj-token', 'demo'))
  // The first-run setup only shows in scenes that ask for it.
  if (!scene.firstRun) await page.addInitScript(() => localStorage.setItem('ai-disco.setupDone', '1'))

  const http = { ...fixtures.http, ...(scene.http ?? {}) }
  await page.route('**/api/**', (route) => {
    const req = route.request()
    const key = `${req.method()} ${new URL(req.url()).pathname}`
    if (!(key in http)) return route.fulfill({ status: 404, body: 'no fixture' })
    return route.fulfill({ json: resolve(http[key]) })
  })
  const wsState = resolve(scene.ws ?? fixtures.ws)
  await page.routeWebSocket(/\/api\/ws/, (ws) => ws.send(JSON.stringify(wsState)))
}

// Runs in the page before the app. Must be self-contained (serialised).
export function installDemoEngine({ ipc, live }) {
  const t0 = performance.now()
  const secs = () => (performance.now() - t0) / 1000
  const state = structuredClone(ipc)
  const callbacks = new Map()
  const listeners = new Map()
  let nextId = 1

  // Songs play on: every { positionSecs, playing } moves with the clock.
  const playOn = (v, t) => {
    if (Array.isArray(v)) return v.map((x) => playOn(x, t))
    if (!v || typeof v !== 'object') return v
    const out = {}
    for (const [k, x] of Object.entries(v)) out[k] = playOn(x, t)
    if (typeof v.positionSecs === 'number' && v.playing !== false) {
      const end = v.durationSecs ?? Infinity
      out.positionSecs = Math.min(end, v.positionSecs + t)
    }
    return out
  }

  // Lights pulse on the beat and walk through the show's colours.
  const animateLooks = (looks, t, bpm) => {
    if (!Array.isArray(looks)) return looks
    const beat = (t * (bpm || 122)) / 60
    const pulse = Math.exp(-(beat % 1) * 3)
    const shift = Math.floor(beat / 4)
    return looks.map((l, i) => {
      if (!l || typeof l !== 'object') return l
      const look = l.look ? l.look : l
      const from = looks[(i + shift) % looks.length]
      const src = from?.look ?? from ?? look
      const moved = {
        ...look,
        r: src.r ?? look.r, g: src.g ?? look.g, b: src.b ?? look.b,
        dimmer: Math.min(1, (look.dimmer ?? 1) * (0.45 + 0.55 * pulse)),
        pan: 0.5 + 0.3 * Math.sin(t * 0.9 + i),
        tilt: 0.5 + 0.2 * Math.cos(t * 0.7 + i * 0.5),
      }
      return l.look ? { ...l, look: moved } : moved
    })
  }

  // A fade to the next song: both decks' gains cross over FADE seconds.
  const FADE = 6
  let fadeAt = null
  const fade = () => {
    if (fadeAt === null) fadeAt = secs()
  }
  const crossfade = (decks, t) => {
    if (fadeAt === null || !decks?.now || !decks.next) return decks
    const f = Math.min(1, (t - fadeAt) / FADE)
    if (f < 1) return { ...decks, now: { ...decks.now, gain: 1 - f }, next: { ...decks.next, gain: f } }
    // Done: the next song is now the playing one, for good.
    const ps = state.player_state
    if (ps.current !== null && ps.current + 1 < ps.playlist.length) ps.current += 1
    // The song after it waits on the other deck.
    const after = ps.current !== null ? ps.playlist[ps.current + 1] : undefined
    const waiting = after && {
      ...decks.now, trackId: after.id, title: after.title, artist: after.artist,
      durationSecs: after.durationSecs, positionSecs: 0, playing: false, gain: 0,
    }
    state.wave_decks = {
      ...state.wave_decks,
      now: { ...decks.next, gain: 1, positionSecs: decks.next.positionSecs - t },
      next: waiting ?? null,
    }
    fadeAt = null
    emit('player-state', playOn(ps, t))
    return playOn(state.wave_decks, t)
  }

  const animate = (cmd, v) => {
    const t = secs()
    if (cmd === 'wave_decks') return crossfade(playOn(v, t), t)
    if (cmd === 'lights_status' && v) {
      return { ...v, looks: animateLooks(v.looks, t, v.bpm), hueLamps: animateLooks(v.hueLamps, t, v.bpm) }
    }
    if (cmd === 'scene_preview' && v) {
      return { ...v, looks: animateLooks(v.looks, t, v.bpm), hue: animateLooks(v.hue, t, v.bpm) }
    }
    return playOn(v, t)
  }

  const emit = (event, payload) => {
    for (const id of listeners.get(event) ?? []) callbacks.get(id)?.({ event, id: 0, payload })
  }

  const handlers = {
    playlist_set: ({ ids }) => {
      const known = [...(state.library_get ?? []), ...(state.player_state?.playlist ?? [])]
      const playlist = ids.map((id) => known.find((x) => x.id === id)).filter(Boolean)
      const ps = state.player_state
      const playingId = ps.current !== null ? ps.playlist[ps.current]?.id : null
      ps.playlist = playlist
      ps.current = playingId ? Math.max(0, playlist.findIndex((x) => x.id === playingId)) : ps.current
      emit('player-state', animate('player_state', ps))
    },
    player_next: () => fade(),
    wishes_approve: ({ id }) => {
      const wish = state.wishes_list.find((w) => w.id === id)
      state.wishes_list = state.wishes_list.filter((w) => w.id !== id)
      if (wish?.tracks?.length) {
        const ps = state.player_state
        const at = (ps.current ?? -1) + 1
        ps.playlist = [...ps.playlist.slice(0, at), ...wish.tracks, ...ps.playlist.slice(at)]
        emit('player-state', playOn(ps, secs()))
      }
    },
    wishes_reject: ({ id }) => {
      state.wishes_list = state.wishes_list.filter((w) => w.id !== id)
    },
    ai_plan_playlist: () => new Promise((r) => setTimeout(() => r(state.ai_plan_playlist), 1800)),
  }

  window.isTauri = true
  // A guest's wish arrives (sent from the phone in the recording).
  const addWish = (wish) => {
    state.wishes_list = [wish, ...state.wishes_list]
  }
  window.__demo = { emit, state, fade, addWish }
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} }
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback: (cb) => {
      const id = nextId++
      callbacks.set(id, cb)
      return id
    },
    unregisterCallback: (id) => callbacks.delete(id),
    convertFileSrc: (p) => p,
    invoke: async (cmd, args = {}) => {
      if (cmd === 'plugin:event|listen') {
        listeners.set(args.event, [...(listeners.get(args.event) ?? []), args.handler])
        return nextId++
      }
      if (cmd.startsWith('plugin:event|')) return nextId++
      if (live && handlers[cmd]) return handlers[cmd](args)
      if (cmd in state) return live ? animate(cmd, state[cmd]) : state[cmd]
      console.warn(`[demo] no fixture for command ${cmd}`)
      return null
    },
  }
}
