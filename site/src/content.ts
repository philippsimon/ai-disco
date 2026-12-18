// Typed access to site/content.json, shared by the website and the video.
import raw from '../content.json'

export type Status = 'available' | 'in-progress' | 'planned'

export interface Feature {
  id: string
  icon: string
  title: string
  text: string
  status: Status
  screenshot?: string
}

export interface Card {
  icon?: string
  title: string
  text: string
  screenshot?: string
}

export interface Content {
  name: string
  tagline: string
  pitch: string
  repo: string
  features: Feature[]
  useCases: Card[]
  steps: Card[]
  video: { intro: string; outro: string }
}

export const content = raw as Content

export const statusLabel: Record<Status, string> = {
  available: 'Available',
  'in-progress': 'In development',
  planned: 'Coming soon',
}

export const shot = (id: string) => `screenshots/${id}.png`
