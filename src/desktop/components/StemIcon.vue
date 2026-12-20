<script setup lang="ts">
// Line icons of the stems (#244): mic, piano keys, note, bass guitar, drum.
defineProps<{ kind: 'vocals' | 'instruments' | 'melody' | 'bass' | 'drums' }>()
</script>

<template>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <template v-if="kind === 'vocals'">
      <rect x="9" y="3" width="6" height="11" rx="3" />
      <path d="M5 11a7 7 0 0014 0M12 18v3M8 21h8" />
    </template>
    <template v-else-if="kind === 'instruments'">
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M7.5 13v7M12 13v7M16.5 13v7" />
      <rect x="6" y="4" width="3" height="9" rx=".5" class="fill" />
      <rect x="10.5" y="4" width="3" height="9" rx=".5" class="fill" />
      <rect x="15" y="4" width="3" height="9" rx=".5" class="fill" />
    </template>
    <template v-else-if="kind === 'melody'">
      <path d="M9 18V5l11-2v13" />
      <circle cx="6" cy="18" r="3" />
      <circle cx="17" cy="16" r="3" />
    </template>
    <template v-else-if="kind === 'bass'">
      <path d="M14.5 9.5L21 3M19 1.5l3.5 3.5" />
      <path d="M14.5 9.5c-1.8-1.8-4.6-1.2-5.6.6-.8 1.3-2.8 1-3.9 2.7-1.6 2.6.9 6.4 4.1 5.6 2-.5 1.9-2.6 3.2-3.5 1.9-1.1 3.6-3.8 2.2-5.4z" />
      <path d="M9 15l1.5-1.5" />
    </template>
    <template v-else>
      <ellipse cx="12" cy="10" rx="8" ry="3" />
      <path d="M4 10v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6" />
      <path d="M7 3l3.5 5.5M17 3l-3.5 5.5" />
    </template>
  </svg>
</template>

<style scoped>
svg { inline-size: 1.2rem; block-size: 1.2rem; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.fill { fill: currentColor; stroke: none; }
</style>
