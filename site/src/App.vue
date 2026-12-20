<script setup lang="ts">
import { shot } from './content'
import { computed, onMounted, ref } from 'vue'
import { locale, localContent as content, localRoadmap as roadmap, setLocale, t } from './i18n'
import { releaseStates } from './roadmap'
import { releaseNotes } from './changelog'
import LanguageSelect from '../../src/shared/LanguageSelect.vue'

const version = __APP_VERSION__
const release = `${content.value.repo}/releases/latest`
const videoSrc = 'video/ai-disco-tour.mp4'
const hasVideo = ref(false)
const isPhone = (id?: string) => !!id && id.startsWith('remote-')
// CHANGELOG.md exists once release-please made the first release.
const changelog = Object.values(import.meta.glob<string>('../../CHANGELOG.md', { query: '?raw', import: 'default', eager: true }))[0] ?? ''
const notes = releaseNotes(changelog, version)
const notesUrl = `${content.value.repo}/releases/tag/v${version}`
const sectionKey = { Features: 'features', 'Bug fixes': 'fixes', Performance: 'performance' } as const
const sectionTitle = (title: string) =>
  title in sectionKey ? t(`changeType.${sectionKey[title as keyof typeof sectionKey]}`) : title
const releaseDate = computed(() =>
  notes?.date ? new Intl.DateTimeFormat(locale.value, { dateStyle: 'long' }).format(new Date(`${notes.date}T12:00:00Z`)) : '',
)
const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1)
const milestones = `${content.value.repo}/milestones?direction=asc&sort=title&state=all`
const releases = computed(() => {
  const states = releaseStates(roadmap.value.releases, version)
  const features = new Map(content.value.features.map((f) => [f.id, f]))
  return roadmap.value.releases.map((r, i) => ({
    ...r,
    state: states[i] ?? 'planned',
    cards: r.features.flatMap((id) => features.get(id) ?? []),
  }))
})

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
      <a v-if="hasVideo" href="#video">{{ t('navVideo') }}</a>
      <a href="#features">{{ t('navFeatures') }}</a>
      <a href="#use-cases">{{ t('navUseCases') }}</a>
      <a href="#how-to">{{ t('navHowTo') }}</a>
      <a v-if="notes" href="#release">{{ t('navRelease') }}</a>
      <a href="#roadmap">{{ t('navRoadmap') }}</a>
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
          <a v-if="hasVideo" class="btn" href="#video">▶ {{ t('watchVideo') }}</a>
          <a class="btn" href="#how-to">{{ t('howItWorks') }}</a>
        </p>
        <p class="small">{{ version === '0.0.0' ? t('earlyPreview') : t('version', { version }) }} · {{ t('license') }}</p>
      </div>
      <figure class="frame hero-shot">
        <img :src="shot('desktop-playlist')" :alt="t('heroAlt')" />
      </figure>
    </section>

    <section v-if="hasVideo" id="video" class="video" aria-labelledby="video-title">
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

    <section v-if="notes" id="release" aria-labelledby="release-title">
      <h2 id="release-title">{{ t('releaseTitle', { version }) }}</h2>
      <p class="intro">
        <template v-if="releaseDate">{{ t('releasedOn', { date: releaseDate }) }} · </template>
        <a :href="notesUrl">{{ t('releaseNotesLink') }}</a>
      </p>
      <div class="card changes">
        <template v-for="sec in notes.sections" :key="sec.title">
          <h3>{{ sectionTitle(sec.title) }}</h3>
          <ul :lang="locale === 'en' ? undefined : 'en'">
            <li v-for="c in sec.changes" :key="c.text">
              {{ sentence(c.text) }}
              <a v-if="c.pr" :href="`${content.repo}/pull/${c.pr}`">#{{ c.pr }}</a>
            </li>
          </ul>
        </template>
        <p v-if="locale !== 'en'" class="small">{{ t('changesInEnglish') }}</p>
      </div>
    </section>

    <section id="roadmap" aria-labelledby="roadmap-title">
      <h2 id="roadmap-title">{{ t('roadmapTitle') }}</h2>
      <p class="intro">{{ t('roadmapIntro') }}</p>
      <ol class="releases">
        <li v-for="r in releases" :key="r.version" class="card release" :class="r.state">
          <p class="release-head">
            <span class="tag">v{{ r.version }}</span>
            <span class="badge" :class="r.state">{{ t(`releaseState.${r.state}`) }}</span>
          </p>
          <h3>{{ r.title }}</h3>
          <p>{{ r.summary }}</p>
          <ul v-if="r.cards.length" class="chips">
            <li v-for="f in r.cards" :key="f.id"><span aria-hidden="true">{{ f.icon }}</span> {{ f.title }}</li>
          </ul>
        </li>
        <li class="card release later">
          <h3>{{ roadmap.later.title }}</h3>
          <p>{{ roadmap.later.summary }}</p>
        </li>
      </ol>
      <p class="intro"><a :href="milestones">{{ t('roadmapLink') }}</a></p>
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

.intro { text-align: center; color: var(--muted); max-width: 46rem; margin: -1rem auto 2rem; }
.releases { list-style: none; padding: 0; margin: 0 auto 2rem; display: grid; gap: 1rem; max-width: 52rem; }
.release { border-inline-start: 4px solid #2a2540; }
.release.released { border-inline-start-color: #6dfca8; }
.release.next { border-inline-start-color: var(--accent); box-shadow: 0 0 30px rgb(200 107 255 / 20%); }
.release p { margin-bottom: 0.6rem; }
.release-head { display: flex; gap: 0.8rem; align-items: center; }
.tag { font-weight: 800; font-variant-numeric: tabular-nums; }
.chips { list-style: none; padding: 0; margin: 0; display: flex; flex-wrap: wrap; gap: 0.4rem; }
.chips li { font-size: 0.85rem; padding: 0.15rem 0.7rem; border-radius: 999px; background: #221d33; }

.changes { max-width: 52rem; margin: 0 auto; }
.changes ul { margin: 0 0 1.2rem; padding-inline-start: 1.2rem; color: var(--muted); }
.changes li { margin-bottom: 0.3rem; }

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
