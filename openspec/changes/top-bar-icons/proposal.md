# Proposal: Icons instead of text in the top bar

## Why

Testing v0.6.0-test, Philipp wants the top bar to show symbols instead of
words (#284): the view switch Music, Lights and Settings and the "Fade to
next" button, and the "AI Disco" logo removed to save space. He picked
draft C (line icons, the active view underlined like the side tabs) and the
skip-forward symbol ⏭ for fading to the next song.

## What Changes

- The view switch shows a music-note icon (Music), a spotlight (Lights) and
  a gear (Settings). The active view is underlined; the name shows as a
  tooltip below the icon. The waiting-wishes badge sits on the music icon.
- "Fade to next" becomes the ⏭ symbol and "Hold to talk" a grey line
  microphone, texts as tooltips. Both move into the mixer: left and right
  of the crossfader, under it in the compact view.
- The crowd camera chip shows only its camera icon; its name and the crowd
  level are the tooltip.
- The crossfade length leaves the top bar and becomes a third knob "Fade"
  in the mixer's main section, under Main and Phones (0 to 20 s, double
  click for 8 s).
- The logo and the "AI Disco" title at the left of the top bar are removed.

## Capabilities

### Modified Capabilities

- `desktop-layout`: top bar view switch and fade button.

## Impact

`src/desktop/App.vue`, `TransportBar.vue`, `CrowdPanel.vue`, `DeckMixer.vue`, `Knob.vue` (step), `TalkButton.vue`, locales, new `ViewIcon.vue`,
`src/shared/theme.css` (tooltip below), tests.
