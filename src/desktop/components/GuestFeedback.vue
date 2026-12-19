<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { DjFeedback } from '../../shared/types'
import { trackLabel } from '../../shared/format'
import * as engine from '../engine'
import { t, tn } from '../../shared/i18n'

const fb = ref<DjFeedback | null>(null)
let timer: ReturnType<typeof setInterval> | undefined

async function refresh() {
  fb.value = await engine.votesFeedback()
}
onMounted(() => {
  void refresh()
  timer = setInterval(refresh, 4000)
})
onUnmounted(() => clearInterval(timer))
</script>

<template>
  <div v-if="fb && (fb.reactions.fire || fb.reactions.love || fb.reactions.tooLoud || fb.voted.length)" class="feedback" data-testid="guest-feedback">
    <span class="reactions" :aria-label="t('desktop.feedback.reactions')">
      <span v-if="fb.reactions.fire">🔥 {{ fb.reactions.fire }}</span>
      <span v-if="fb.reactions.love">❤️ {{ fb.reactions.love }}</span>
      <span v-if="fb.reactions.tooLoud" class="loud" role="status">🔊 {{ tn('desktop.feedback.tooLoud', fb.reactions.tooLoud) }}</span>
    </span>
    <span v-if="fb.voted.length" class="voted">
      {{ t('desktop.feedback.topVoted') }}
      <span v-for="s in fb.voted.slice(0, 3)" :key="s.id" class="song">👍 {{ s.votes }} {{ trackLabel(s) }}</span>
    </span>
  </div>
</template>

<style scoped>
.feedback { display: flex; flex-direction: column; gap: 0.25rem; padding: 0.45rem 0.6rem; border-radius: var(--radius-sm); background: var(--surface-2); font-size: 0.85rem; }
.reactions { display: flex; gap: 0.75rem; flex-wrap: wrap; }
.loud { color: var(--danger); }
.voted { color: var(--muted); display: flex; flex-wrap: wrap; gap: 0.25rem 0.6rem; }
.song { color: var(--text); min-width: 0; overflow-wrap: anywhere; }
</style>
