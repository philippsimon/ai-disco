<script setup lang="ts">
// Push-to-talk: the music ducks while the button is held (#85). A click
// without holding (keyboard, screen reader) toggles instead.
import { ref } from 'vue'
import { t } from './i18n'

// `icon`: only a line microphone with the text as tooltip (desktop top bar, #284).
const props = defineProps<{ send: (on: boolean) => Promise<unknown>; icon?: boolean }>()
const on = ref(false)
let pressedAt = 0

async function set(v: boolean) {
  if (on.value === v) return
  on.value = v
  await props.send(v)
}

function down() {
  pressedAt = Date.now()
  void set(true)
}

function up() {
  // A long press ends on release; a short tap keeps talking until tapped again.
  if (on.value && Date.now() - pressedAt > 400) void set(false)
}

function click() {
  if (Date.now() - pressedAt > 400 || pressedAt === 0) void set(!on.value)
  pressedAt = 0
}
</script>

<template>
  <button
    type="button"
    class="talk"
    data-testid="talk"
    :aria-pressed="on"
    :class="{ on, 'icon has-tip tip-below': icon }"
    :aria-label="icon ? (on ? t('common.talking') : t('common.talk')) : undefined"
    :data-tip="icon ? (on ? t('common.talking') : t('common.talk')) : undefined"
    @pointerdown="down"
    @pointerup="up"
    @pointercancel="up"
    @pointerleave="up"
    @click="click"
  >
    <svg v-if="icon" viewBox="0 0 24 24" aria-hidden="true">
      <rect x="9" y="3" width="6" height="11" rx="3" />
      <path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M8.5 21h7" />
    </svg>
    <template v-else>🎤 {{ on ? t('common.talking') : t('common.talk') }}</template>
  </button>
</template>

<style scoped>
.talk { touch-action: none; user-select: none; }
.talk.icon { display: grid; place-items: center; }
.talk.icon svg { inline-size: 1.15rem; block-size: 1.15rem; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.talk.on { background: var(--accent, #ff2d95); color: #fff; border-color: transparent; }
</style>
