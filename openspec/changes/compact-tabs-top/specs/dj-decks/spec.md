## ADDED Requirements

### Requirement: Side tabs up to the top bar in the compact layout
When the channel mixer is hidden, the side column with the source tabs SHALL span from the top bar to the bottom edge of the window, and the deck and the playlist SHALL share the column left of it. With the channel mixer shown, the deck SHALL span the full width above the playlist and the side column.

#### Scenario: Compact layout
- **WHEN** the DJ hides the channel mixer in a 1920 × 1080 window
- **THEN** the tabs start right under the top bar and the mixer, the live waves and the playlist are left of them

#### Scenario: Full layout
- **WHEN** the DJ shows the channel mixer
- **THEN** the deck spans the full width and the tabs start under it
