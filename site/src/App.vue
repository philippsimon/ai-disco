<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { shot } from './content'
import { locale, localContent as content, setLocale, t } from './i18n'
import LanguageSelect from '../../src/shared/LanguageSelect.vue'

const version = __APP_VERSION__
const release = `${content.value.repo}/releases/latest`
const videoSrc = 'video/ai-disco-tour.mp4'
const hasVideo = ref(false)
const isPhone = (id?: string) => !!id && id.startsWith('remote-')

onMounted(async () => {
  try {
    hasVideo.value = (await fetch(videoSrc, { method: 'HEAD' })).ok
  } catch {
    hasVideo.value = false
  }
})
</script>

<template>
  <header class="nav">
    <a href="#top" class="logo"><img :src="'icon.png'" alt="" width="28" height="28" />{{ content.name }}</a>
    <nav :aria-label="t('sections')">
      <a href="#features">{{ t('navFeatures') }}</a>
      <a href="#use-cases">{{ t('navUseCases') }}</a>
      <a href="#how-to">{{ t('navHowTo') }}</a>
      <a :href="content.repo">GitHub</a>
      <LanguageSelect :model-value="locale" :label="t('language')" @update:model-value="setLocale" />
    </nav>
  </header>

  <main id="top">
    <section class="hero">
      <div class="lights" aria-hidden="true"><span /><span /><span /></div>
      <div class="hero-text">
        <h1><span class="glow">{{ content.tagline }}</span></h1>
        <p class="pitch">{{ content.pitch }}</p>
        <p class="cta">
          <a class="btn primary" :href="release">{{ t('download') }}</a>
          <a class="btn" href="#how-to">{{ t('howItWorks') }}</a>
        </p>
        <p class="small">{{ version === '0.0.0' ? t('earlyPreview') : t('version', { version }) }} · {{ t('license') }}</p>
      </div>
      <figure class="frame hero-shot">
        <img :src="shot('desktop-playlist')" :alt="t('heroAlt')" />
      </figure>
    </section>

    <section v-if="hasVideo" class="video" aria-labelledby="video-title">
      <h2 id="video-title">{{ t('videoTitle') }}</h2>
      <video class="frame" :src="videoSrc" controls preload="metadata" :poster="shot('desktop-playlist')" />
    </section>

    <section id="features" aria-labelledby="features-title">
      <h2 id="features-title">{{ t('featuresTitle') }}</h2>
      <ul class="grid">
        <li v-for="f in content.features" :key="f.id" class="card">
          <span class="icon" aria-hidden="true">{{ f.icon }}</span>
          <h3>{{ f.title }}</h3>
          <p>{{ f.text }}</p>
          <span class="badge" :class="f.status">{{ t(`status.${f.status}`) }}</span>
        </li>
      </ul>
    </section>

    <section id="use-cases" aria-labelledby="use-title">
      <h2 id="use-title">{{ t('useCasesTitle') }}</h2>
      <ul class="grid four">
        <li v-for="u in content.useCases" :key="u.title" class="card">
          <span class="icon" aria-hidden="true">{{ u.icon }}</span>
          <h3>{{ u.title }}</h3>
          <p>{{ u.text }}</p>
        </li>
      </ul>
    </section>

    <section id="how-to" aria-labelledby="how-title">
      <h2 id="how-title">{{ t('howToTitle') }}</h2>
      <ol class="steps">
        <li v-for="(s, i) in content.steps" :key="s.title" class="step">
          <div class="step-text">
            <span class="num" aria-hidden="true">{{ i + 1 }}</span>
            <h3>{{ s.title }}</h3>
            <p>{{ s.text }}</p>
          </div>
          <figure v-if="s.screenshot" class="frame" :class="{ phone: isPhone(s.screenshot) }">
            <img :src="shot(s.screenshot)" :alt="t('screenshotAlt', { title: s.title })" loading="lazy" />
          </figure>
        </li>
      </ol>
    </section>

    <section class="final">
      <h2>{{ t('finalTitle') }}</h2>
      <p><a class="btn primary" :href="release">{{ t('getIt') }}</a></p>
    </section>
  </main>

  <footer>
    <p>
      {{ t('footerLicense') }} · <a :href="content.repo">{{ t('footerSource') }}</a> · {{ t('footerNote') }}
    </p>
  </footer>
</template>

<style scoped>
.nav {
  position: sticky; top: 0; z-index: 10;
  display: flex; justify-content: space-between; align-items: center; gap: 1rem;
  padding: 0.8rem clamp(1rem, 4vw, 3rem);
  background: rgb(13 11 20 / 85%); backdrop-filter: blur(8px);
  border-bottom: 1px solid #221d33;
}
.logo { white-space: nowrap; display: flex; align-items: center; gap: 0.5rem; font-weight: 700; color: var(--text); text-decoration: none; }
.nav nav { display: flex; gap: 1.2rem; flex-wrap: wrap; align-items: center; }
.nav nav a { color: var(--muted); text-decoration: none; }
.nav nav a:hover { color: var(--text); }

main > section { padding: 4rem clamp(1rem, 6vw, 6rem); max-width: 1200px; margin: 0 auto; }
h2 { font-size: clamp(1.6rem, 3vw, 2.3rem); text-align: center; margin-bottom: 2rem; }

.hero {
  position: relative; display: grid; gap: 3rem; align-items: center;
  grid-template-columns: 1fr 1.2fr; min-height: 70vh;
}
.hero h1 { font-size: clamp(2.2rem, 5vw, 3.6rem); }
.pitch { font-size: 1.15rem; color: var(--muted); }
.cta { display: flex; gap: 0.8rem; flex-wrap: wrap; margin: 1.6rem 0 0.8rem; }
.small { font-size: 0.85rem; color: var(--muted); }
.hero-shot { transform: perspective(1400px) rotateY(var(--tilt, -8deg)); }
.lights { position: absolute; inset: 0; pointer-events: none; overflow: hidden; z-index: -1; }
.lights span {
  position: absolute; width: 40vw; height: 40vw; border-radius: 50%; filter: blur(90px); opacity: 0.35;
  animation: drift 12s ease-in-out infinite alternate;
}
.lights span:nth-child(1) { background: var(--accent); top: -10%; left: -10%; }
.lights span:nth-child(2) { background: var(--accent-2); bottom: -20%; right: 0; animation-delay: -4s; }
.lights span:nth-child(3) { background: #ff4fa3; top: 30%; left: 40%; width: 25vw; height: 25vw; animation-delay: -8s; }
@keyframes drift { to { transform: translate(8vw, 6vh) scale(1.2); } }

.video { text-align: center; }
.video video { width: 100%; max-width: 960px; margin: 0 auto; display: block; }

.grid { list-style: none; padding: 0; margin: 0; display: grid; gap: 1.2rem; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); }
.card { background: var(--surface); border: 1px solid #2a2540; border-radius: 16px; padding: 1.4rem; }
.card h3 { font-size: 1.15rem; margin-top: 0.6rem; }
.card p { color: var(--muted); margin: 0 0 1rem; }
.icon { font-size: 2rem; }

.steps { list-style: none; padding: 0; margin: 0; display: grid; gap: 4rem; }
.step { display: grid; grid-template-columns: 1fr 1.4fr; gap: 3rem; align-items: center; }
.step:nth-child(even) .step-text { order: 2; }
.step .frame.phone { max-width: 300px; justify-self: center; }
.num {
  display: inline-grid; place-items: center; width: 2.4rem; height: 2.4rem; border-radius: 50%;
  background: linear-gradient(135deg, var(--accent), var(--accent-2)); color: #0d0b14; font-weight: 800; margin-bottom: 0.8rem;
}
.step p { color: var(--muted); font-size: 1.05rem; }

.final { text-align: center; }
footer { text-align: center; color: var(--muted); font-size: 0.85rem; padding: 2rem 1rem 3rem; border-top: 1px solid #221d33; }

@media (max-width: 600px) {
  .nav nav a { display: none; }
}
@media (max-width: 800px) {
  .hero, .step { grid-template-columns: 1fr; }
  .step:nth-child(even) .step-text { order: 0; }
  .hero-shot { transform: none; }
}
</style>
