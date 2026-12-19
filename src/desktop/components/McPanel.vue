<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { Announcement, McSettings } from '../../shared/types'
import * as engine from '../engine'
import { announce, voicesFor } from '../mc'
import { locale, t } from '../../shared/i18n'

const settings = ref<McSettings | null>(null)
const writing = ref<string | null>(null)
const message = ref('')
const voices = ref<SpeechSynthesisVoice[]>([])

function loadVoices() {
  voices.value = voicesFor(locale.value)
}

onMounted(async () => {
  settings.value = await engine.mcSettings()
  loadVoices()
  if (typeof speechSynthesis !== 'undefined') speechSynthesis.onvoiceschanged = loadVoices
})

const sorted = computed(() => settings.value?.announcements ?? [])

async function save() {
  if (settings.value) await engine.setMcSettings(JSON.parse(JSON.stringify(settings.value)) as McSettings)
  settings.value = await engine.mcSettings()
}

function add() {
  settings.value?.announcements.push({ id: '', title: t('desktop.mc.newTitle'), text: '', at: null, done: false })
  void save()
}

function remove(i: number) {
  settings.value?.announcements.splice(i, 1)
  void save()
}

async function write(a: Announcement) {
  writing.value = a.id
  message.value = ''
  try {
    a.text = await engine.mcWrite(a.title, locale.value)
    await save()
  } catch (e) {
    message.value = String(e)
  } finally {
    writing.value = null
  }
}

async function speakNow(a: Announcement) {
  await announce(a.text, a.at ? a.id : null, locale.value, settings.value?.voice ?? null)
  settings.value = await engine.mcSettings()
}

function setTime(a: Announcement, v: string) {
  a.at = v || null
  a.done = false
  void save()
}
</script>

<template>
  <section v-if="settings" class="card" aria-labelledby="mc-heading">
    <h2 id="mc-heading">{{ t('desktop.settings.mc') }}</h2>
    <p class="muted">{{ t('desktop.mc.hint') }}</p>
    <ul class="list">
      <li v-for="(a, i) in sorted" :key="a.id || i" data-testid="announcement">
        <div class="row">
          <input v-model="a.title" class="title" :aria-label="t('desktop.mc.title')" @change="save" />
          <label class="time">
            {{ t('desktop.mc.at') }}
            <input type="time" :value="a.at ?? ''" @change="setTime(a, ($event.target as HTMLInputElement).value)" />
          </label>
          <span v-if="a.done" class="badge">{{ t('desktop.mc.done') }}</span>
        </div>
        <textarea v-model="a.text" rows="2" :aria-label="t('desktop.mc.text')" :placeholder="t('desktop.mc.textPlaceholder')" @change="save" />
        <div class="row">
          <button type="button" class="primary" data-testid="speak" :disabled="!a.text.trim()" @click="speakNow(a)">
            {{ t('desktop.mc.speak') }}
          </button>
          <button type="button" :disabled="writing !== null" @click="write(a)">
            {{ writing === a.id ? t('desktop.mc.writing') : t('desktop.mc.write') }}
          </button>
          <button type="button" class="small" @click="remove(i)">{{ t('desktop.sound.removeRule') }}</button>
        </div>
      </li>
    </ul>
    <button type="button" class="add" data-testid="add-announcement" @click="add">{{ t('desktop.mc.add') }}</button>
    <p v-if="message" class="warn" role="alert">{{ message }}</p>
    <label class="field">
      {{ t('desktop.mc.duck', { db: settings.duckDb.toFixed(0) }) }}
      <input v-model.number="settings.duckDb" type="range" min="-40" max="-6" step="1" @change="save" />
    </label>
    <label class="check"><input v-model="settings.showText" type="checkbox" @change="save" /> {{ t('desktop.mc.showText') }}</label>
    <label v-if="voices.length" class="field">
      {{ t('desktop.mc.voice') }}
      <select v-model="settings.voice" @change="save">
        <option :value="null">{{ t('desktop.mc.defaultVoice') }}</option>
        <option v-for="v in voices" :key="v.name" :value="v.name">{{ v.name }}</option>
      </select>
    </label>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.9rem; }
.list li { display: flex; flex-direction: column; gap: 0.4rem; padding-block-end: 0.8rem; border-block-end: 1px solid var(--border); }
.row { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
.title { flex: 1 1 12rem; font-weight: 600; }
.time { display: flex; gap: 0.4rem; align-items: center; color: var(--muted); font-size: 0.85rem; }
textarea { inline-size: 100%; resize: vertical; }
.badge { font-size: 0.75rem; padding: 0.1rem 0.5rem; border-radius: 1rem; background: var(--surface-2); color: var(--muted); }
.add { align-self: flex-start; }
.check { display: flex; gap: 0.5rem; align-items: center; }
.field { display: flex; flex-direction: column; gap: 0.25rem; color: var(--muted); font-size: 0.85rem; max-inline-size: 24rem; }
.warn { margin: 0; color: var(--warning, #ffb020); }
</style>
