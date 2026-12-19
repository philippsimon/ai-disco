<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue'
import { MOMENT_TAGS, WATERMARK_TAG, type EventImage, type ImageSettings } from '../../shared/types'
import * as engine from '../engine'
import { t, tn } from '../../shared/i18n'

const images = ref<EventImage[]>([])
const urls = reactive(new Map<string, string>())
const settings = ref<ImageSettings | null>(null)
const showing = ref<string | null>(null)
const newTag = reactive<Record<string, string>>({})
const errors = ref<string[]>([])
const adding = ref(false)
let timer: ReturnType<typeof setInterval> | undefined

const SUGGESTED = [...MOMENT_TAGS, WATERMARK_TAG] as const
type BuiltinTag = (typeof SUGGESTED)[number]
const isBuiltin = (tag: string): tag is BuiltinTag => (SUGGESTED as readonly string[]).includes(tag)
const showingName = computed(() => images.value.find((i) => i.id === showing.value)?.name ?? null)

/** Translated name of a built-in tag, the tag itself for free tags. */
const tagLabel = (tag: string) => (isBuiltin(tag) ? t(`desktop.images.tags.${tag}`) : tag)

async function loadUrls() {
  for (const img of images.value) {
    if (!urls.has(img.id)) urls.set(img.id, await engine.imageUrl(img))
  }
  for (const [id, url] of urls) {
    if (!images.value.some((i) => i.id === id)) {
      URL.revokeObjectURL(url)
      urls.delete(id)
    }
  }
}

async function refresh() {
  images.value = await engine.images()
  await loadUrls()
}

async function poll() {
  showing.value = (await engine.lightsStatus()).image?.id ?? null
}

onMounted(async () => {
  settings.value = await engine.imageSettings()
  await refresh()
  await poll()
  timer = setInterval(poll, 1000)
})
onUnmounted(() => {
  clearInterval(timer)
  for (const url of urls.values()) URL.revokeObjectURL(url)
})

async function add() {
  const paths = await engine.pickImages(t('desktop.images.pickTitle'))
  if (!paths.length) return
  adding.value = true
  try {
    const [, failed] = await engine.addImages(paths)
    errors.value = failed
    await refresh()
  } finally {
    adding.value = false
  }
}

async function save(img: EventImage, tags: string[], priority: number) {
  const updated = await engine.updateImage(img.id, { tags, priority })
  images.value = images.value.map((i) => (i.id === img.id ? updated : i))
}

function addTag(img: EventImage, raw: string) {
  const tag = raw.trim().toLowerCase()
  newTag[img.id] = ''
  if (tag && !img.tags.includes(tag)) void save(img, [...img.tags, tag], img.priority)
}

const removeTag = (img: EventImage, tag: string) => save(img, img.tags.filter((x) => x !== tag), img.priority)

async function remove(img: EventImage) {
  await engine.removeImage(img.id)
  await refresh()
}

async function saveSettings() {
  if (settings.value) await engine.setImageSettings(settings.value)
}

const rgb = (c: number[]) => `rgb(${c.join(',')})`
</script>

<template>
  <section class="images" :aria-label="t('desktop.images.title')">
    <header>
      <h2>{{ t('desktop.images.title') }} <small>({{ images.length }})</small></h2>
      <button type="button" :disabled="adding" @click="add">
        {{ adding ? t('desktop.images.adding') : t('desktop.images.add') }}
      </button>
      <label v-if="settings">
        <input v-model="settings.lightColors" type="checkbox" @change="saveSettings" />
        {{ t('desktop.images.lightColors') }}
      </label>
      <span class="now" data-testid="images-now">
        {{ showingName ? t('desktop.images.showing', { name: showingName }) : t('desktop.images.showingNone') }}
      </span>
    </header>
    <p class="help">{{ t('desktop.images.help') }}</p>
    <p v-for="e in errors" :key="e" role="alert" class="warn">{{ e }}</p>
    <p v-if="images.length === 0" class="empty">{{ t('desktop.images.empty') }}</p>
    <ul>
      <li v-for="img in images" :key="img.id" :class="{ live: img.id === showing, off: img.priority === 0 }">
        <img v-if="urls.get(img.id)" :src="urls.get(img.id)" :alt="img.name" />
        <div class="body">
          <div class="row">
            <strong class="name" :title="img.name">{{ img.name }}</strong>
            <span class="swatches" :aria-label="tn('desktop.images.colors', img.colors.length)">
              <i v-for="(c, k) in img.colors" :key="k" :style="{ background: rgb(c) }" />
            </span>
            <button type="button" class="del" :aria-label="t('desktop.images.remove', { name: img.name })" @click="remove(img)">
              ×
            </button>
          </div>
          <label class="row">
            {{ t('desktop.images.priority') }}
            <select
              :value="img.priority"
              :aria-label="t('desktop.images.priorityOf', { name: img.name })"
              @change="save(img, img.tags, Number(($event.target as HTMLSelectElement).value))"
            >
              <option v-for="p in [0, 1, 2, 3, 4, 5]" :key="p" :value="p">
                {{ p === 0 ? t('desktop.images.priorityOff') : p === 5 ? t('desktop.images.priorityTop') : p }}
              </option>
            </select>
          </label>
          <div class="tags">
            <span v-for="tag in img.tags" :key="tag" class="chip">
              {{ tagLabel(tag) }}
              <button type="button" :aria-label="t('desktop.images.removeTag', { tag: tagLabel(tag) })" @click="removeTag(img, tag)">×</button>
            </span>
            <input
              v-model="newTag[img.id]"
              :placeholder="t('desktop.images.tagPlaceholder')"
              :aria-label="t('desktop.images.addTagTo', { name: img.name })"
              @keydown.enter.prevent="addTag(img, newTag[img.id] ?? '')"
            />
          </div>
          <div class="suggest">
            <button
              v-for="tag in SUGGESTED.filter((x) => !img.tags.includes(x))"
              :key="tag"
              type="button"
              @click="addTag(img, tag)"
            >
              + {{ tagLabel(tag) }}
            </button>
          </div>
        </div>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.images { display: flex; flex-direction: column; min-height: 0; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; }
header { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; }
h2 { margin: 0; font-size: 1.15rem; }
small, .help, .empty, .now { color: var(--muted); }
.help { margin: 0.5rem 0; font-size: 0.9rem; }
.now { margin-inline-start: auto; }
.warn { margin: 0.25rem 0; padding: 0.4rem 0.6rem; border-radius: 8px; background: color-mix(in srgb, var(--danger) 22%, var(--surface)); }
ul { list-style: none; margin: 0; padding: 0; overflow: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr)); gap: 0.75rem; }
li { display: flex; flex-direction: column; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; background: var(--surface-2); }
li.live { border-color: var(--accent); box-shadow: 0 0 0 2px var(--accent); }
li.off img { opacity: 0.35; }
img { width: 100%; height: 9rem; object-fit: contain; background: repeating-conic-gradient(#221d33 0 25%, #1a1628 0 50%) 0 0 / 16px 16px; }
.body { display: flex; flex-direction: column; gap: 0.4rem; padding: 0.6rem; }
.row { display: flex; gap: 0.5rem; align-items: center; }
.name { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.swatches { display: flex; gap: 2px; }
.swatches i { width: 0.9rem; height: 0.9rem; border-radius: 3px; }
.del { padding: 0 0.5rem; }
.tags, .suggest { display: flex; flex-wrap: wrap; gap: 0.3rem; align-items: center; }
.chip { display: inline-flex; gap: 0.2rem; align-items: center; background: var(--surface-3); border-radius: 999px; padding-block: 0.1rem; padding-inline: 0.6rem 0.2rem; font-size: 0.85rem; }
.chip button { padding: 0 0.35rem; border: 0; background: none; }
.tags input { flex: 1; min-width: 6rem; padding: 0.2rem 0.5rem; }
.suggest button { font-size: 0.75rem; padding: 0.1rem 0.45rem; opacity: 0.8; }
</style>
