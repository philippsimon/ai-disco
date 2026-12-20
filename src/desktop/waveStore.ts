// Waveforms of the songs on the decks (#243), shared by the live waves and
// the song overviews. WaveDecks fetches them; not deeply reactive because
// the canvases redraw every frame anyway.
import { shallowRef } from 'vue'
import type { WaveData } from './wave'

export const waveStore = shallowRef(new Map<string, WaveData>())
