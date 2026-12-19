# Proposal: Guest wishes as a tab, icon tabs with tooltips

## Why

Testing v0.4.0-test, Philipp wants the guest wishes as one more tab next to
AI, Library, YouTube, Saved and Timeline, and the tabs as icons instead of
text, with the name shown on hover (#212). He picked line icons with an
underline for the active tab.

## What Changes

- The right column of the music view is one tabbed panel: AI, Library,
  YouTube, Saved, Timeline and Guest wishes. Guest wishes get the full
  height of the column.
- Tabs show line icons; the active tab is underlined; hovering or focusing
  a tab shows its name as a tooltip. The wishes tab shows the number of
  waiting wishes on its icon.

## Capabilities

### Modified Capabilities

- `desktop-layout`: side tabs and where guest wishes are shown.

## Impact

`src/desktop/App.vue`, new `SourceIcon.vue`, `App.test.ts`, website text.
