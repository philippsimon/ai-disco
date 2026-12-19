<script setup lang="ts">
// Line icons of the side tabs (#212): AI, library, YouTube, saved, timeline, guest wishes.
export type SourceIconName = 'ai' | 'library' | 'youtube' | 'saved' | 'timeline' | 'wishes'
defineProps<{ name: SourceIconName }>()
</script>

<template>
  <svg viewBox="0 0 24 24" aria-hidden="true" class="source-icon">
    <template v-if="name === 'ai'">
      <path d="M12 3l1.8 4.7 4.7 1.8-4.7 1.8L12 16l-1.8-4.7-4.7-1.8 4.7-1.8z" />
      <path d="M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z" />
    </template>
    <template v-else-if="name === 'library'">
      <circle cx="12" cy="12" r="9" />
      <circle cx="12" cy="12" r="2.5" />
      <path d="M12 3a9 9 0 0 1 9 9" />
    </template>
    <template v-else-if="name === 'youtube'">
      <rect x="2.5" y="5.5" width="19" height="13" rx="4" />
      <path d="M10 9.2v5.6l4.8-2.8z" class="fill" />
    </template>
    <path v-else-if="name === 'saved'" d="M6 3.5h12v17l-6-4-6 4z" />
    <template v-else-if="name === 'timeline'">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3.5 2" />
    </template>
    <template v-else>
      <path d="M4 5h16v11H9l-5 4z" />
      <path d="M12 13.5s-3-1.8-3-3.6A1.6 1.6 0 0 1 12 9a1.6 1.6 0 0 1 3 .9c0 1.8-3 3.6-3 3.6z" class="fill" />
    </template>
  </svg>
</template>

<style scoped>
.source-icon { inline-size: 1.35rem; block-size: 1.35rem; display: block; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.fill { fill: currentColor; stroke: none; }
</style>
