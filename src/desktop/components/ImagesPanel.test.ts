import { mount, flushPromises } from '@vue/test-utils'
import ImagesPanel from './ImagesPanel.vue'
import * as engine from '../engine'
import type { EventImage } from '../../shared/types'

const logo: EventImage = {
  id: 'abc',
  name: 'logo.png',
  mime: 'image/png',
  width: 10,
  height: 10,
  tags: ['rock'],
  priority: 3,
  colors: [[255, 0, 0]],
}

vi.mock('../engine', () => ({
  images: vi.fn(async () => [logo]),
  imageUrl: vi.fn(async () => 'blob:logo'),
  imageSettings: vi.fn(async () => ({ lightColors: true })),
  setImageSettings: vi.fn(),
  lightsStatus: vi.fn(async () => ({ image: { id: 'abc', scale: 0.55 } })),
  updateImage: vi.fn(async (_id: string, u: { tags: string[]; priority: number }) => ({ ...logo, ...u })),
  removeImage: vi.fn(),
  addImages: vi.fn(async () => [[], ['notes.txt: Unsupported image. Use PNG, JPEG, WebP or GIF.']]),
  pickImages: vi.fn(async () => ['/x/notes.txt']),
}))

describe('ImagesPanel', () => {
  it('shows images with tags, sets priority and adds a moment tag', async () => {
    const w = mount(ImagesPanel)
    await flushPromises()
    expect(w.text()).toContain('logo.png')
    expect(w.get('[data-testid="images-now"]').text()).toContain('logo.png')
    expect(w.get('img').attributes('src')).toBe('blob:logo')

    await w.get('select').setValue('5')
    expect(engine.updateImage).toHaveBeenLastCalledWith('abc', { tags: ['rock'], priority: 5 })
    await flushPromises()

    await w.findAll('.suggest button').find((b) => b.text() === '+ Chorus')!.trigger('click')
    expect(engine.updateImage).toHaveBeenLastCalledWith('abc', { tags: ['rock', 'chorus'], priority: 5 })
    await flushPromises()
    expect(w.findAll('.chip').map((c) => c.text())).toEqual(['rock ×', 'Chorus ×'])
  })

  it('reports files that could not be added', async () => {
    const w = mount(ImagesPanel)
    await flushPromises()
    await w.findAll('header button')[0]!.trigger('click')
    await flushPromises()
    expect(w.get('[role="alert"]').text()).toContain('notes.txt')
  })
})
