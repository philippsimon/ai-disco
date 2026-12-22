<script setup lang="ts">
// Stem buttons of a deck (#244, layout A6): vocals, then the framed
// instruments group (its head switches melody, bass and drums together).
// The button's look shows on/off; the tooltip only names the action.
import { computed, onUnmounted, ref, watch } from 'vue'
import type { DeckWave, Stem, StemStatus } from '../../shared/types'
import { locale, t } from '../../shared/i18n'
import * as engine from '../engine'
import StemIcon from './StemIcon.vue'
import { stemLevels } from '../deckView'

const props = defineProps<{ deck: DeckWave; lane: string; small?: boolean }>()
const emit = defineEmits<{ error: [unknown] }>()

// Always shown (Philipp 2026-12-20, #273): greyed out with the reason as
// tooltip until the song's stems are ready.
const ready = computed(() => !!props.deck.stems)
const status = ref<StemStatus | null>(null)
const enabled = ref(true)
let timer: ReturnType<typeof setInterval> | undefined
async function poll() {
  try {
    const [st, set] = await Promise.all([engine.stemStatus(), engine.stemSettings()])
    status.value = st
    enabled.value = set.enabled
  } catch {
    status.value = null
  }
}
watch(
  ready,
  (r) => {
    clearInterval(timer)
    timer = undefined
    if (!r && !props.deck.youtube) {
      void poll()
      timer = setInterval(poll, 2000)
    }
  },
  { immediate: true },
)
onUnmounted(() => clearInterval(timer))
const pct = (p: number) => new Intl.NumberFormat(locale.value, { maximumFractionDigits: 0 }).format(p * 100)
const why = computed(() => {
  if (ready.value) return null
  if (props.deck.youtube) return t('desktop.decks.errors.youtubeStems')
  if (!enabled.value) return t('desktop.deck.stems.off')
  const st = status.value
  if (st?.phase === 'unavailable') return t('desktop.stems.unavailable')
  if (st?.phase === 'error') return t('desktop.stems.failed', { error: st.error ?? '' })
  if (st?.phase === 'separating' && st.title === props.deck.title) return t('desktop.deck.stems.running', { pct: pct(st.progress) })
  return t('desktop.deck.stems.pending')
})
const tip = (name: string) => why.value ?? name

const on = computed(() => props.deck.stems ?? [true, true, true, true])
const ORDER: Stem[] = ['vocals', 'melody', 'bass', 'drums']
const isOn = (s: Stem) => on.value[ORDER.indexOf(s)]
const instrumentsOn = computed(() => isOn('melody') || isOn('bass') || isOn('drums'))
// The stem filter (#295) fades the colours out until a stem is silent.
const levels = computed(() => stemLevels(on.value, props.deck.strip))
const level = (s: Stem) => levels.value[ORDER.indexOf(s)] ?? 1
const instrumentsLevel = computed(() => Math.max(level('melody'), level('bass'), level('drums')))
const look = (l: number) => (l > 0 && l < 1 ? { filter: `saturate(${l.toFixed(2)})` } : undefined)


async function set(stems: Stem[], value: boolean) {
  try {
    for (const s of stems) await engine.deckStem(props.deck.trackId, s, value)
  } catch (e) {
    emit('error', e)
  }
}
const toggle = (s: Stem) => set([s], !isOn(s))
const toggleInstruments = () => set(['melody', 'bass', 'drums'], !instrumentsOn.value)
</script>

<template>
  <div class="stems" :class="{ pending: !ready, small }" data-testid="stems">
    <button
      type="button"
      class="stem vocals has-tip"
      :class="{ off: level('vocals') === 0 }"
      :style="look(level('vocals'))"
      :aria-pressed="isOn('vocals')"
      :aria-label="t('desktop.deck.stems.vocals')"
      :data-tip="tip(t('desktop.deck.stems.vocals'))"
      :disabled="!ready"
      :data-testid="`stem-${lane}-vocals`"
      @click="toggle('vocals')"
    >
      <StemIcon kind="vocals" />
    </button>
    <div class="group">
      <button
        type="button"
        class="stem instruments has-tip"
        :class="{ off: instrumentsLevel === 0 }"
        :style="look(instrumentsLevel)"
        :aria-pressed="instrumentsOn"
        :aria-label="t('desktop.deck.stems.instruments')"
        :data-tip="tip(t('desktop.deck.stems.instruments'))"
        :disabled="!ready"
        :data-testid="`stem-${lane}-instruments`"
        @click="toggleInstruments"
      >
        <StemIcon kind="instruments" />
      </button>
      <span class="sep" aria-hidden="true" />
      <button
        v-for="s in (['melody', 'bass', 'drums'] as const)"
        :key="s"
        type="button"
        class="stem has-tip"
        :class="[s, { off: level(s) === 0 }]"
        :style="look(level(s))"
        :aria-pressed="isOn(s)"
        :aria-label="t(`desktop.deck.stems.${s}`)"
        :data-tip="tip(t(`desktop.deck.stems.${s}`))"
        :disabled="!ready"
        :data-testid="`stem-${lane}-${s}`"
        @click="toggle(s)"
      >
        <StemIcon :kind="s" />
      </button>
    </div>
  </div>
</template>

<style scoped>
/* Plain style: flat buttons in the stem colours (#244). */
.stems { display: flex; align-items: center; gap: 0.3rem; flex: none; }
.group { display: flex; align-items: center; gap: 0.2rem; padding: 0.15rem; border: 1px solid color-mix(in srgb, #e9e4ff 25%, transparent); border-radius: 9px; }
.sep { inline-size: 1px; block-size: 1.7rem; background: color-mix(in srgb, #e9e4ff 25%, transparent); margin-inline: 0.1rem; }
.stem { --c: #e9e4ff; inline-size: 2.1rem; block-size: 2.3rem; padding: 0; display: grid; place-items: center; border-radius: 7px; border: 1px solid var(--c); color: var(--c); background: color-mix(in srgb, var(--c) 14%, var(--surface-2)); }
.stem.vocals { --c: var(--stem-vocals); }
.stem.melody { --c: var(--stem-melody); }
.stem.bass { --c: var(--stem-bass); }
.stem.drums { --c: var(--stem-drums); }
.stem.off { border-color: var(--border); color: var(--muted); background: var(--surface-2); }
/* Not ready yet: grey and faint, the tooltip says why. */
.pending .stem { border-color: var(--border); color: var(--muted); background: var(--surface-2); opacity: 0.5; cursor: help; }
.pending .stem:disabled { pointer-events: auto; }
.small { gap: 0.2rem; }
.small .group { padding: 0.05rem; gap: 0.1rem; border-radius: 6px; }
.small .sep { block-size: 1rem; }
.small .stem { inline-size: 1.5rem; block-size: 1.3rem; border-radius: 5px; }
.small .stem :deep(svg) { inline-size: 0.85rem; block-size: 0.85rem; }
</style>
