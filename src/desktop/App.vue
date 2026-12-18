<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { engineInfo, type EngineInfo } from './engine'

const info = ref<EngineInfo | null>(null)

onMounted(async () => {
  info.value = await engineInfo()
})
</script>

<template>
  <main>
    <h1>AI Disco</h1>
    <p data-testid="engine-info">
      {{ info ? `${info.name} engine ${info.version}` : 'Engine not connected' }}
    </p>
  </main>
</template>

<style scoped>
main { padding: 2rem; }
h1 { color: var(--accent); }
</style>
