<script setup lang="ts">
import { computed } from 'vue'
import type { EngineInfo } from '../engine'
import type { SettingsSection } from '../settings'
import AiSettingsPanel from './AiSettingsPanel.vue'
import RemotePanel from './RemotePanel.vue'
import GuestSettingsPanel from './GuestSettingsPanel.vue'
import AudioPanel from './AudioPanel.vue'
import WaveSettingsPanel from './WaveSettingsPanel.vue'
import DeckSettingsPanel from './DeckSettingsPanel.vue'
import StemSettingsPanel from './StemSettingsPanel.vue'
import YouTubeSettingsPanel from './YouTubeSettingsPanel.vue'
import McPanel from './McPanel.vue'
import RulesPanel from './RulesPanel.vue'
import LightsPanel from './LightsPanel.vue'
import ControlPanel from './ControlPanel.vue'
import VideoPanel from './VideoPanel.vue'
import ImagesPanel from './ImagesPanel.vue'
import LibrarySettingsPanel from './LibrarySettingsPanel.vue'
import HistoryPanel from './HistoryPanel.vue'
import UpdateSettings from './UpdateSettings.vue'
import PreparePanel from './PreparePanel.vue'
import LanguageSelect from '../../shared/LanguageSelect.vue'
import { locale, setLocale, t } from '../../shared/i18n'

const props = defineProps<{ section: SettingsSection; info: EngineInfo | null }>()
const emit = defineEmits<{ 'update:section': [section: SettingsSection]; setup: [] }>()

/** Section ids with a 24×24 SVG path for their icon. */
const SECTIONS: { id: SettingsSection; icon: string }[] = [
  { id: 'ai', icon: 'M12 2l2.2 5.8L20 10l-5.8 2.2L12 18l-2.2-5.8L4 10l5.8-2.2zM19 15l1 2.5 2.5 1-2.5 1L19 22l-1-2.5-2.5-1 2.5-1z' },
  { id: 'library', icon: 'M4 3h3v18H4zm5 0h3v18H9zm5.2.6l2.9-.8 4.7 17.4-2.9.8z' },
  { id: 'remote', icon: 'M8 2h8a2 2 0 012 2v16a2 2 0 01-2 2H8a2 2 0 01-2-2V4a2 2 0 012-2zm0 3v13h8V5zm4 14.2a1 1 0 100 1.6 1 1 0 000-1.6z' },
  { id: 'guests', icon: 'M9 11a4 4 0 110-8 4 4 0 010 8zm7 0a3 3 0 110-6 3 3 0 010 6zM1 20c0-3.3 3.6-6 8-6s8 2.7 8 6zm16.5 0c0-2-1-3.7-2.6-4.9 3.4.1 6.1 2.2 6.1 4.9z' },
  { id: 'audio', icon: 'M3 9h4l5-4v14l-5-4H3zm13.5 3a4.5 4.5 0 00-2.5-4v8a4.5 4.5 0 002.5-4zM14 3.2v2.1a7 7 0 010 13.4v2.1a9 9 0 000-17.6z' },
  { id: 'mc', icon: 'M12 14a3 3 0 003-3V5a3 3 0 00-6 0v6a3 3 0 003 3zm5-3a5 5 0 01-10 0H5a7 7 0 006 6.9V21h2v-3.1a7 7 0 006-6.9z' },
  { id: 'lights', icon: 'M9 21h6v-1H9zm3-19a7 7 0 00-4 12.7V18h8v-3.3A7 7 0 0012 2z' },
  { id: 'control', icon: 'M3 6h18a1 1 0 011 1v10a1 1 0 01-1 1H3a1 1 0 01-1-1V7a1 1 0 011-1zm1 2v2h2V8zm4 0v2h2V8zm4 0v2h2V8zm4 0v2h2V8zM4 12v2h2v-2zm4 3v1h8v-1zm8-3v2h2v-2z' },
  { id: 'video', icon: 'M3 5h18a1 1 0 011 1v11a1 1 0 01-1 1h-7v2h3v1H7v-1h3v-2H3a1 1 0 01-1-1V6a1 1 0 011-1zm7 3v6l5-3z' },
  { id: 'images', icon: 'M4 4h16a2 2 0 012 2v12a2 2 0 01-2 2H4a2 2 0 01-2-2V6a2 2 0 012-2zm0 13h16l-5-6-4 5-3-3zm4-7.5a1.5 1.5 0 100-3 1.5 1.5 0 000 3z' },
  { id: 'history', icon: 'M13 3a9 9 0 00-9 9H1l3.9 3.9L9 12H6a7 7 0 117 7 7 7 0 01-4.9-2l-1.4 1.4A9 9 0 1013 3zm-1 5v5l4.3 2.5.7-1.2-3.5-2.1V8z' },
  { id: 'prepare', icon: 'M9 16.2L4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z' },
  { id: 'general', icon: 'M19.4 13a7.5 7.5 0 000-2l2.1-1.6-2-3.5-2.5 1a7 7 0 00-1.7-1L15 3h-4l-.4 2.9a7 7 0 00-1.7 1l-2.5-1-2 3.5L6.6 11a7.5 7.5 0 000 2l-2.1 1.6 2 3.5 2.5-1a7 7 0 001.7 1L11 21h4l.4-2.9a7 7 0 001.7-1l2.5 1 2-3.5zM13 15.5a3.5 3.5 0 110-7 3.5 3.5 0 010 7z' },
]

const current = computed(() => props.section)
</script>

<template>
  <div class="settings">
    <nav class="sections" :aria-label="t('desktop.settings.sections')">
      <button
        v-for="s in SECTIONS"
        :key="s.id"
        type="button"
        :aria-current="current === s.id ? 'page' : undefined"
        :data-section="s.id"
        @click="emit('update:section', s.id)"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="s.icon" /></svg>
        <span>{{ t(`desktop.settings.${s.id}`) }}</span>
      </button>
    </nav>
    <div class="content">
      <AiSettingsPanel v-if="current === 'ai'" />
      <LibrarySettingsPanel v-else-if="current === 'library'" />
      <RemotePanel v-else-if="current === 'remote'" />
      <template v-else-if="current === 'guests'">
        <GuestSettingsPanel />
        <RulesPanel />
      </template>
      <template v-else-if="current === 'audio'">
        <AudioPanel />
        <WaveSettingsPanel />
        <DeckSettingsPanel />
        <StemSettingsPanel />
        <YouTubeSettingsPanel />
      </template>
      <McPanel v-else-if="current === 'mc'" />
      <LightsPanel v-else-if="current === 'lights'" />
      <ControlPanel v-else-if="current === 'control'" />
      <VideoPanel v-else-if="current === 'video'" />
      <ImagesPanel v-else-if="current === 'images'" />
      <HistoryPanel v-else-if="current === 'history'" />
      <PreparePanel v-else-if="current === 'prepare'" />
      <section v-else class="card" aria-labelledby="general-heading">
        <h2 id="general-heading">{{ t('desktop.settings.general') }}</h2>
        <label class="field">
          {{ t('common.language') }}
          <LanguageSelect :model-value="locale" :label="t('common.language')" @update:model-value="setLocale" />
        </label>
        <UpdateSettings v-if="info" />
        <button type="button" data-testid="run-setup" @click="emit('setup')">{{ t('desktop.setup.again') }}</button>
        <p class="muted" data-testid="engine-version">
          {{ info ? t('desktop.engineInfo', { name: info.name, version: info.version }) : t('desktop.engineMissing') }}
        </p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.settings { flex: 1; min-height: 0; display: grid; grid-template-columns: 13.5rem minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); gap: 1rem; }
.sections { display: flex; flex-direction: column; gap: 0.25rem; padding: 0.5rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); align-self: start; }
.sections button { display: flex; align-items: center; gap: 0.65rem; text-align: start; background: transparent; border-color: transparent; padding: 0.55rem 0.7rem; color: var(--muted); }
.sections button:hover { color: var(--text); }
.sections button[aria-current='page'] { background: color-mix(in srgb, var(--accent) 18%, var(--surface-2)); color: var(--text); border-color: color-mix(in srgb, var(--accent) 40%, transparent); }
.sections svg { flex: none; width: 1.15rem; height: 1.15rem; fill: currentColor; }
.content { min-width: 0; min-height: 0; overflow: auto; display: flex; flex-direction: column; }
.content > :deep(section) { flex: none; }
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.9rem; }
h2 { margin: 0; font-size: 1.15rem; }
.field { display: flex; flex-direction: column; gap: 0.3rem; color: var(--muted); font-size: 0.85rem; align-items: flex-start; }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; }
@media (max-width: 819px) {
  .settings { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
  .sections { flex-direction: row; flex-wrap: wrap; }
  .sections button { padding: 0.45rem 0.6rem; }
}
</style>
