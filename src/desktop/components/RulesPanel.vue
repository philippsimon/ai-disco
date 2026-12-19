<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { ContentRules } from '../../shared/types'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const rules = ref<ContentRules | null>(null)
const text = ref({ songs: '', artists: '', genres: '' })

const lines = (s: string) => s.split('\n').map((x) => x.trim()).filter(Boolean)

onMounted(async () => {
  const r = await engine.rules()
  rules.value = r
  text.value = { songs: r.songs.join('\n'), artists: r.artists.join('\n'), genres: r.genres.join('\n') }
})

async function save() {
  if (!rules.value) return
  const r: ContentRules = {
    songs: lines(text.value.songs),
    artists: lines(text.value.artists),
    genres: lines(text.value.genres),
    noExplicit: rules.value.noExplicit,
  }
  rules.value = r
  await engine.setRules(r)
}
</script>

<template>
  <section class="card" aria-labelledby="rules-heading">
    <h2 id="rules-heading">{{ t('desktop.rules.title') }}</h2>
    <p class="muted">{{ t('desktop.rules.hint') }}</p>
    <div v-if="rules" class="fields">
      <label class="check" data-testid="no-explicit">
        <input v-model="rules.noExplicit" type="checkbox" @change="save" />
        {{ t('desktop.rules.noExplicit') }}
      </label>
      <div class="grid">
        <label class="field">
          {{ t('desktop.rules.genres') }}
          <textarea v-model="text.genres" rows="4" :placeholder="t('desktop.rules.genresPlaceholder')" data-testid="rules-genres" @change="save" />
        </label>
        <label class="field">
          {{ t('desktop.rules.artists') }}
          <textarea v-model="text.artists" rows="4" :placeholder="t('desktop.rules.artistsPlaceholder')" @change="save" />
        </label>
        <label class="field">
          {{ t('desktop.rules.songs') }}
          <textarea v-model="text.songs" rows="4" :placeholder="t('desktop.rules.songsPlaceholder')" @change="save" />
        </label>
      </div>
      <small class="muted">{{ t('desktop.rules.onePerLine') }}</small>
    </div>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.fields { display: flex; flex-direction: column; gap: 0.6rem; min-width: 0; }
.grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); gap: 0.6rem; }
.check { display: flex; gap: 0.5rem; align-items: center; }
.field { display: flex; flex-direction: column; gap: 0.25rem; color: var(--muted); font-size: 0.85rem; min-width: 0; }
textarea { resize: vertical; }
</style>
