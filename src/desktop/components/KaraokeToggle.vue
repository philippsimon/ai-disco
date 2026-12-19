<script setup lang="ts">
// Karaoke button (#100): plays the songs without their lead vocals.
import { onMounted, ref } from 'vue'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const off = ref(false)
const ready = ref(false)

onMounted(async () => {
  try {
    off.value = await engine.vocalsOff()
    ready.value = true
  } catch {
    ready.value = false
  }
})

async function toggle() {
  const next = !off.value
  await engine.setVocalsOff(next)
  off.value = next
}
</script>

<template>
  <button
    type="button"
    class="karaoke"
    data-testid="vocals-off"
    :disabled="!ready"
    :aria-pressed="off"
    :title="t('desktop.transport.vocalsOffHint')"
    @click="toggle"
  >
    🎤 {{ off ? t('desktop.transport.vocalsBack') : t('desktop.transport.vocalsOff') }}
  </button>
</template>

<style scoped>
.karaoke[aria-pressed='true'] { background: var(--accent-2); color: var(--bg); }
</style>
