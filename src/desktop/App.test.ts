import { mount, flushPromises } from '@vue/test-utils'
import App from './App.vue'
import { deckView } from './deckView'

describe('desktop App', () => {
  it('shows that the engine is not connected outside Tauri', async () => {
    const w = mount(App)
    await flushPromises()
    expect(w.get('[data-testid="engine-info"]').text()).toBe('Engine not connected')
  })

  it('hides the live controls and the decks while the settings are open', async () => {
    const w = mount(App, { attachTo: document.body, global: { stubs: { SettingsView: true } } })
    await flushPromises()
    expect(w.get('[data-testid=live-controls]').isVisible()).toBe(true)
    expect(w.find('[data-testid=deck]').exists()).toBe(true)
    await w.get('[data-testid="open-settings"]').trigger('click')
    expect(w.get('[data-testid=live-controls]').isVisible()).toBe(false)
    expect(w.find('[data-testid=deck]').exists()).toBe(false)
    w.unmount()
  })

  it('puts the live controls in the top bar and the decks above the music, with no bar at the bottom (#242)', async () => {
    const w = mount(App, { attachTo: document.body })
    await flushPromises()
    expect(w.get('header.top').find('.transport').exists()).toBe(true)
    const deck = w.get('[data-testid="deck"]')
    expect(deck.findAll('.deck-panel')).toHaveLength(2)
    // The deck comes before the music view, nothing follows it.
    const app = w.get('.app').element
    expect(app.lastElementChild?.matches('main.music')).toBe(true)
    expect(deck.element.compareDocumentPosition(w.get('main.music').element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    w.unmount()
  })

  it('shows the side tabs as icons with their name, guest wishes included (#212)', async () => {
    const w = mount(App)
    await flushPromises()
    const tabs = w.findAll('[role=tab]')
    expect(tabs.map((b) => b.attributes('data-testid'))).toEqual(['ai-tab', 'library-tab', 'youtube-tab', 'saved-tab', 'timeline-tab', 'wishes-tab'])
    for (const b of tabs) {
      expect(b.find('svg').exists()).toBe(true)
      expect(b.attributes('data-tip')).toBe(b.attributes('aria-label'))
      expect(b.text()).toBe('')
    }
    expect(w.get('[data-testid=wishes-tab]').attributes('data-tip')).toBe('Guest wishes')
    await w.get('[data-testid=wishes-tab]').trigger('click')
    expect(w.get('[data-testid=wishes-tab]').attributes('aria-selected')).toBe('true')
    w.unmount()
  })

  it('lets the side tabs reach up to the top bar in the compact layout only (#286)', async () => {
    const before = { ...deckView.value }
    const w = mount(App, { attachTo: document.body })
    await flushPromises()
    deckView.value = { ...before, channels: true }
    await flushPromises()
    expect(w.get('.app').classes()).not.toContain('tabs-top')
    deckView.value = { ...before, channels: false }
    await flushPromises()
    expect(w.get('.app').classes()).toContain('tabs-top')
    // The tabs and the playlist stay in the music view, the deck stays above it.
    expect(w.get('main.music').find('.add [role=tablist]').exists()).toBe(true)
    expect(w.get('main.music').find('.playlist').exists()).toBe(true)
    deckView.value = before
    w.unmount()
  })

  it('shows the views as icons with their name, without the logo (#284, library #291)', async () => {
    const w = mount(App)
    await flushPromises()
    const views = w.findAll('nav.views button')
    expect(views.map((b) => b.attributes('data-testid'))).toEqual(['open-music', 'open-library', 'open-lights', 'open-settings'])
    expect(views.map((b) => b.attributes('data-tip'))).toEqual(['Music', 'Library', 'Lights', 'Settings'])
    for (const b of views) {
      expect(b.find('svg').exists()).toBe(true)
      expect(b.attributes('aria-label')).toBe(b.attributes('data-tip'))
      expect(b.text()).toBe('')
    }
    expect(w.find('header.top h1').exists()).toBe(false)
    expect(w.find('header.top .logo').exists()).toBe(false)
    w.unmount()
  })
})
