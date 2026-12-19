<script setup lang="ts">
// Push-to-talk: the music ducks while the button is held (#85). A click
// without holding (keyboard, screen reader) toggles instead.
import { ref } from 'vue'
import { t } from './i18n'

const props = defineProps<{ send: (on: boolean) => Promise<unknown> }>()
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
    :class="{ on }"
    @pointerdown="down"
    @pointerup="up"
    @pointercancel="up"
    @pointerleave="up"
    @click="click"
  >
    🎤 {{ on ? t('common.talking') : t('common.talk') }}
  </button>
</template>

<style scoped>
.talk { touch-action: none; user-select: none; }
.talk.on { background: var(--accent, #ff2d95); color: #fff; border-color: transparent; }
</style>
