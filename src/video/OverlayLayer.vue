<script setup lang="ts">
// Now-playing lower third, guest wish QR code, info line and countdown over
// the whole show canvas (so a video wall shows each of them once), in the
// colours of the song (#118).
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { t } from '../shared/i18n'
import type { Dedication, Overlays, Rgb, ShowDeck } from '../shared/types'
import { countdownAt, nowPlayingVisible } from './overlays'
import { css, pick, vivid } from './palette'

const props = defineProps<{
  overlays: Overlays
  deck: ShowDeck | undefined
  /** Lead song position in seconds. */
  pos: number
  playing: boolean
  /** Screen key, for the QR code request. */
  screenKey: string
  /** A guest's approved dedication for this song (#96). */
  dedication?: Dedication | null
  /** Text the MC speaks now (#104). */
  announcement?: string | null
  /** Wall clock for the countdown (tests set it). */
  now?: number
}>()

const clock = ref(Date.now())
let timer: ReturnType<typeof setInterval> | undefined
onMounted(() => (timer = setInterval(() => (clock.value = Date.now()), 250)))
onUnmounted(() => clearInterval(timer))

const FALLBACK: Rgb[] = [
  [0.6, 0.2, 1],
  [1, 0.2, 0.6],
]
const colors = computed(() => (props.deck?.palette.length ? props.deck.palette : FALLBACK).map(vivid))
const vars = computed(() => ({ '--c0': css(pick(colors.value, 0)), '--c1': css(pick(colors.value, 1)) }))

const nowPlaying = computed(
  () => props.overlays.nowPlaying && props.playing && !!props.deck?.title && nowPlayingVisible(props.pos),
)
const countdown = computed(() => countdownAt(props.overlays.countdownTo, props.now ?? clock.value))
const qrUrl = computed(() => `/api/show/guest-qr?key=${encodeURIComponent(props.screenKey)}`)
</script>

<template>
  <div class="overlays" :style="vars">
    <Transition name="slide">
      <div v-if="nowPlaying && deck" :key="deck.trackId" class="now" data-testid="now-playing">
        <span class="label">{{ t('video.nowPlaying') }}</span>
        <strong>{{ deck.title }}</strong>
        <span v-if="deck.artist" class="artist">{{ deck.artist }}</span>
      </div>
    </Transition>
    <Transition name="fade">
      <figure v-if="dedication && playing" class="dedication" data-testid="dedication">
        <blockquote>{{ dedication.text }}</blockquote>
        <figcaption v-if="dedication.name">{{ t('common.from', { name: dedication.name }) }}</figcaption>
      </figure>
    </Transition>
    <Transition name="fade">
      <p v-if="announcement" class="announcement" data-testid="announcement">{{ announcement }}</p>
    </Transition>
    <p v-if="overlays.info" class="info" data-testid="info">{{ overlays.info }}</p>
    <figure v-if="overlays.wishQr" class="qr" data-testid="wish-qr">
      <img :src="qrUrl" alt="" />
      <figcaption>
        <strong>{{ t('video.wishSong') }}</strong>
        <span v-if="overlays.wifi">{{ overlays.wifi }}</span>
      </figcaption>
    </figure>
    <template v-if="countdown.kind === 'counting'">
      <p v-if="countdown.big" :key="countdown.text" class="count big" data-testid="countdown">{{ countdown.text }}</p>
      <p v-else class="count" data-testid="countdown">
        <span v-if="overlays.countdownLabel" class="label">{{ overlays.countdownLabel }}</span>
        {{ countdown.text }}
      </p>
    </template>
    <p v-else-if="countdown.kind === 'done'" class="count big done" data-testid="countdown">
      {{ overlays.countdownLabel || '🎉' }}
    </p>
  </div>
</template>

<style scoped>
.overlays {
  position: absolute;
  inset: 0;
  pointer-events: none;
  container-type: size;
  font-family: system-ui, sans-serif;
  color: #fff;
}
.now {
  position: absolute;
  inset-inline-start: 4cqw;
  inset-block-end: 8cqh;
  max-width: 60cqw;
  display: flex;
  flex-direction: column;
  padding-block: 1.2cqh;
  padding-inline: 2cqw;
  border-inline-start: 0.6cqw solid var(--c0);
  background: linear-gradient(90deg, rgb(0 0 0 / 70%), rgb(0 0 0 / 20%));
  border-radius: 0.6cqw;
}
.now .label, .count .label { font-size: 2.2cqh; text-transform: uppercase; letter-spacing: 0.2em; color: var(--c1); }
.now strong { font-size: 5cqh; line-height: 1.1; }
.now .artist { font-size: 3.2cqh; opacity: 0.85; }
.info {
  position: absolute;
  margin: 0;
  inset-block-start: 3cqh;
  inset-inline: 20cqw;
  text-align: center;
  font-size: 3.6cqh;
  font-weight: 600;
  padding-block: 0.8cqh;
  padding-inline: 2cqw;
  background: rgb(0 0 0 / 55%);
  border-block-end: 0.4cqh solid var(--c1);
  border-radius: 0.6cqw;
}
.qr {
  position: absolute;
  margin: 0;
  inset-inline-end: 3cqw;
  inset-block-end: 5cqh;
  width: 15cqh;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.8cqh;
  text-align: center;
}
.qr img { width: 100%; border-radius: 1cqh; box-shadow: 0 0 2cqh var(--c0); background: #fff; }
.qr figcaption { display: flex; flex-direction: column; font-size: 2cqh; text-shadow: 0 0 1cqh #000; }
.qr figcaption strong { font-size: 2.6cqh; color: var(--c1); }
.count {
  position: absolute;
  margin: 0;
  inset-block-start: 3cqh;
  inset-inline-end: 3cqw;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  font-size: 6cqh;
  font-weight: 800;
  font-variant-numeric: tabular-nums;
  text-shadow: 0 0 2cqh var(--c0);
}
.count.big {
  inset: 0;
  align-items: center;
  justify-content: center;
  font-size: 40cqh;
  color: var(--c1);
  animation: pop 1s ease-out;
}
.count.done { font-size: 14cqh; text-align: center; animation: none; }
@keyframes pop { from { transform: scale(1.3); opacity: 0.4; } to { transform: scale(1); opacity: 1; } }
.dedication {
  position: absolute;
  margin: 0;
  inset-block-start: 14cqh;
  inset-inline: 12cqw;
  text-align: center;
  padding-block: 2cqh;
  padding-inline: 3cqw;
  border-radius: 2cqh;
  background: rgb(0 0 0 / 55%);
  box-shadow: 0 0 4cqh var(--c0);
  border: 0.4cqh solid var(--c1);
}
.announcement {
  position: absolute;
  margin: 0;
  inset-block-start: 30cqh;
  inset-inline: 8cqw;
  text-align: center;
  padding: 3cqh 3cqw;
  border-radius: 2cqh;
  background: rgb(0 0 0 / 70%);
  border: 0.4cqh solid var(--c0);
  font-size: 7cqh;
  font-weight: 800;
  line-height: 1.15;
}
.dedication blockquote { margin: 0; font-size: 6cqh; font-weight: 700; font-style: italic; line-height: 1.15; }
.dedication figcaption { margin-block-start: 1cqh; font-size: 3cqh; color: var(--c1); }
.fade-enter-active, .fade-leave-active { transition: opacity 800ms ease; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
.slide-enter-active, .slide-leave-active { transition: opacity 500ms ease, transform 500ms ease; }
.slide-enter-from, .slide-leave-to { opacity: 0; transform: translateX(-4cqw); }
</style>
