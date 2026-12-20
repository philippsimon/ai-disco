// The mixer as the deck mixer polls it (#261), shared with the waveform
// lanes (blinking before the automix loads the next song) and the playlist
// (deck stripes that follow the crossfader).
import { ref } from 'vue'
import type { MixerStatus } from '../shared/types'

export const mixerStatus = ref<MixerStatus | null>(null)
/** Crossfader as shown: 0 = all deck A .. 1 = all deck B, moving smoothly. */
export const crossfaderPos = ref(0)
