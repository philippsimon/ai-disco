<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { FindLinks, Wish, WishStatus } from '../../shared/types'
import { trackLabel } from '../../shared/format'
import * as engine from '../engine'
import GuestFeedback from './GuestFeedback.vue'
import { locale, t } from '../../shared/i18n'

const emit = defineEmits<{ waiting: [count: number]; openSettings: [] }>()

const wishes = ref<Wish[]>([])
const enabled = ref(true)
const error = ref('')
let timer: ReturnType<typeof setInterval> | undefined

const waiting = computed(() => wishes.value.filter((w) => w.status === 'needsApproval'))
const others = computed(() => wishes.value.filter((w) => w.status !== 'needsApproval'))

const status = (s: WishStatus) => t(`desktop.wishes.status.${s}`)

async function refresh() {
  wishes.value = await engine.wishes()
  emit('waiting', waiting.value.length)
}

onMounted(async () => {
  enabled.value = (await engine.guestSettings()).enabled
  await refresh()
  timer = setInterval(refresh, 3000)
})
onUnmounted(() => clearInterval(timer))

async function decide(id: number, approve: boolean) {
  error.value = ''
  try {
    await (approve ? engine.approveWish(id) : engine.rejectWish(id))
  } catch (e) {
    error.value = String(e)
  }
  await refresh()
}

async function dedicate(id: number, show: boolean) {
  error.value = ''
  try {
    await engine.decideDedication(id, show)
  } catch (e) {
    error.value = String(e)
  }
  await refresh()
}

// Find links per wish id; null while the lookup runs.
const finds = ref<Record<number, FindLinks | null>>({})
const canFind = (w: Wish) => w.kind === 'song' && w.status === 'notFound'

async function find(w: Wish) {
  error.value = ''
  finds.value = { ...finds.value, [w.id]: null }
  try {
    finds.value = { ...finds.value, [w.id]: await engine.findLinks(w.text, locale.value, w.pick?.videoId ?? null) }
  } catch (e) {
    const { [w.id]: _, ...rest } = finds.value
    finds.value = rest
    error.value = String(e)
  }
}

async function openLink(url: string) {
  error.value = ''
  try {
    await engine.openSongLink(url)
  } catch (e) {
    error.value = String(e)
  }
}

const label = (w: Wish) => (w.kind === 'song' ? `♪ ${w.text}` : `≋ ${w.text}`)
</script>

<template>
  <section class="panel" aria-labelledby="wishes-heading">
    <div class="head">
      <h2 id="wishes-heading">
        {{ t('desktop.wishes.title') }}
        <span v-if="waiting.length" class="count">{{ waiting.length }}</span>
      </h2>
      <button type="button" class="link" @click="emit('openSettings')">{{ t('desktop.wishes.setup') }}</button>
    </div>
    <div v-if="!enabled" class="notice">{{ t('desktop.wishes.off') }}</div>
    <GuestFeedback v-else />
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
    <div class="scroll">
      <h3>{{ t('desktop.wishes.waitingTitle', { count: waiting.length }) }}</h3>
      <p v-if="!waiting.length" class="muted">{{ t('desktop.wishes.nothing') }}</p>
      <ul>
        <li v-for="w in waiting" :key="w.id" class="wish waiting">
          <div class="text">
            <strong>{{ label(w) }}</strong>
            <small v-if="w.name" class="from">{{ t('common.from', { name: w.name }) }}</small>
            <div v-if="w.dedication" class="dedication" data-testid="dedication">
              <span>“{{ w.dedication }}”</span>
              <small class="status">{{ t(`desktop.wishes.dedicationStatus.${w.dedicationStatus}`) }}</small>
              <button v-if="w.dedicationStatus !== 'approved'" type="button" class="small" @click="dedicate(w.id, true)">
                {{ t('desktop.wishes.showDedication') }}
              </button>
              <button v-if="w.dedicationStatus !== 'rejected'" type="button" class="small" @click="dedicate(w.id, false)">
                {{ t('desktop.wishes.hideDedication') }}
              </button>
            </div>
            <div class="muted">{{ w.tracks.map(trackLabel).join(' · ') }}</div>
            <div class="muted">{{ w.reason }}</div>
          </div>
          <div class="actions">
            <button type="button" class="primary" @click="decide(w.id, true)">{{ t('desktop.wishes.playIt') }}</button>
            <button type="button" @click="decide(w.id, false)">{{ t('desktop.wishes.reject') }}</button>
          </div>
        </li>
      </ul>
      <h3>{{ t('desktop.wishes.all') }}</h3>
      <p v-if="!others.length" class="muted">{{ t('desktop.wishes.none') }}</p>
      <ul>
        <li v-for="w in others" :key="w.id" class="wish" :class="w.status">
          <div class="text">
            <strong>{{ label(w) }}</strong>
            <small v-if="w.name" class="from">{{ t('common.from', { name: w.name }) }}</small>
            <div v-if="w.dedication" class="dedication" data-testid="dedication">
              <span>“{{ w.dedication }}”</span>
              <small class="status">{{ t(`desktop.wishes.dedicationStatus.${w.dedicationStatus}`) }}</small>
              <button v-if="w.dedicationStatus !== 'approved'" type="button" class="small" @click="dedicate(w.id, true)">
                {{ t('desktop.wishes.showDedication') }}
              </button>
              <button v-if="w.dedicationStatus !== 'rejected'" type="button" class="small" @click="dedicate(w.id, false)">
                {{ t('desktop.wishes.hideDedication') }}
              </button>
            </div>
            <div class="muted">{{ w.tracks.map(trackLabel).join(' · ') || w.reason }}</div>
            <div v-if="w.pick" class="muted" data-testid="picked">{{ t('desktop.wishes.picked', { source: t(`guest.search.source.${w.pick.source}`) }) }}</div>
            <div v-if="canFind(w) && w.id in finds" class="find" data-testid="find-links">
              <span v-if="finds[w.id] === null" class="muted">{{ t('desktop.wishes.find.searching') }}</span>
              <template v-else-if="finds[w.id]">
                <p class="muted">{{ t('desktop.wishes.find.hint') }}</p>
                <p v-if="finds[w.id]!.found" class="muted">{{ t('desktop.wishes.find.found', { song: finds[w.id]!.found! }) }}</p>
                <button v-if="finds[w.id]!.portal" type="button" class="small" data-testid="find-portal" @click="openLink(finds[w.id]!.portal!)">
                  {{ t('desktop.wishes.find.portal') }}
                </button>
                <button v-if="finds[w.id]!.store" type="button" class="small" data-testid="find-store" @click="openLink(finds[w.id]!.store!)">
                  {{ t('desktop.wishes.find.store') }}
                </button>
                <button type="button" class="small" data-testid="find-youtube" @click="openLink(finds[w.id]!.youtube)">
                  {{ t('desktop.wishes.find.youtube') }}
                </button>
                <button type="button" class="small" data-testid="find-amazon" @click="openLink(finds[w.id]!.amazon)">
                  {{ t('desktop.wishes.find.amazon') }}
                </button>
              </template>
            </div>
          </div>
          <span class="status">{{ status(w.status) }}</span>
          <button v-if="canFind(w) && !(w.id in finds)" type="button" class="small" data-testid="find-song" @click="find(w)">
            {{ t('desktop.wishes.find.open') }}
          </button>
          <button v-if="(w.status === 'rejected' || w.status === 'blocked') && w.tracks.length" type="button" class="small" @click="decide(w.id, true)">
            {{ t('desktop.wishes.playAnyway') }}
          </button>
        </li>
      </ul>
    </div>
  </section>
</template>

<style scoped>
.panel { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; display: flex; flex-direction: column; gap: 0.5rem; min-height: 0; }
.head { display: flex; justify-content: space-between; align-items: baseline; gap: 0.5rem; flex-wrap: wrap; }
h2 { margin: 0; font-size: 1.05rem; display: flex; align-items: center; gap: 0.4rem; }
.count { background: var(--accent-2); color: var(--bg); border-radius: 999px; padding: 0 0.45rem; font-size: 0.8rem; }
h3 { font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 0.9rem 0 0.35rem; }
h3:first-child { margin-top: 0; }
.link { background: none; border: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; font-size: 0.85rem; }
.link:hover:not(:disabled) { background: none; text-decoration: underline; }
.notice { padding: 0.5rem 0.75rem; border-radius: var(--radius-sm); background: var(--surface-2); color: var(--muted); font-size: 0.85rem; }
.scroll { overflow: auto; min-height: 0; flex: 1; }
ul { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 0.4rem; }
.wish { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; padding: 0.5rem 0.6rem; border-radius: var(--radius-sm); background: var(--surface-2); }
.wish.waiting { border: 1px solid color-mix(in srgb, var(--accent-2) 50%, transparent); }
.text { flex: 1 1 10rem; min-width: 0; overflow-wrap: anywhere; }
.actions { display: flex; gap: 0.35rem; }
.actions button, .small { padding: 0.3rem 0.7rem; font-size: 0.85rem; }
.muted { color: var(--muted); font-size: 0.82rem; margin: 0; }
.from { margin-inline-start: 0.35rem; color: var(--muted); }
.status { color: var(--muted); font-size: 0.8rem; }
.wish.played, .wish.notFound, .wish.rejected, .wish.blocked { opacity: 0.6; }
.warn { color: var(--danger); margin: 0; }
.dedication { display: flex; gap: 0.35rem; align-items: center; flex-wrap: wrap; margin-block: 0.25rem; font-style: italic; }
.dedication button { font-style: normal; }
.find { display: flex; gap: 0.35rem; align-items: center; flex-wrap: wrap; margin-block-start: 0.35rem; }
.find p { flex-basis: 100%; }
.wish.notFound:has(.find), .wish.notFound:has([data-testid='find-song']) { opacity: 1; }
</style>
