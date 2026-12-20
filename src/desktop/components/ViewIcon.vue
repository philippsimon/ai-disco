<script setup lang="ts">
// Icons of the top bar (#284): the views music, lights and settings as line
// icons (and the library, #291), and the filled skip-forward symbol of "fade to next".
export type ViewIconName = 'music' | 'library' | 'lights' | 'settings' | 'next'
defineProps<{ name: ViewIconName }>()
</script>

<template>
  <svg v-if="name === 'next'" viewBox="0 0 24 24" aria-hidden="true" class="view-icon filled">
    <path d="M3 6v12l8-6z" />
    <path d="M11 6v12l8-6z" />
    <rect x="19" y="6" width="2.2" height="12" rx="0.5" />
  </svg>
  <svg v-else :viewBox="name === 'lights' ? '2 2 20 20' : '0 0 24 24'" aria-hidden="true" class="view-icon">
    <template v-if="name === 'music'">
      <path d="M9 18V5l11-2v13" />
      <circle cx="6" cy="18" r="3" />
      <circle cx="17" cy="16" r="3" />
    </template>
    <template v-else-if="name === 'library'">
      <path d="M4 4v16M8.5 4v16" />
      <path d="M13 4.5l4.5 15.5" />
      <path d="M19.5 4v16" />
    </template>
    <template v-else-if="name === 'lights'">
      <rect x="3" y="8" width="9" height="6" rx="1.5" transform="rotate(-25 7.5 11)" />
      <path d="M8 14.5V20M5 20h6" />
      <path d="M13.5 7l4.5-2.5M14.5 10.5h5M14 14l4 2.5" />
    </template>
    <template v-else>
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
    </template>
  </svg>
</template>

<style scoped>
.view-icon { inline-size: 1.25rem; block-size: 1.25rem; display: block; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.view-icon.filled { fill: currentColor; stroke: none; inline-size: 1.15rem; block-size: 1.15rem; }
</style>
