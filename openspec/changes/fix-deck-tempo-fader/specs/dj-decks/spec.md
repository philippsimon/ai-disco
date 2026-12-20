## ADDED Requirements

### Requirement: Smooth tempo fader
The tempo fader SHALL follow the DJ's hand without jumping back while it is dragged, and the deck's sound SHALL bend smoothly to the new tempo without gaps or clicks.

#### Scenario: Drag the tempo fader
- **WHEN** the DJ drags deck A's tempo fader from 0 % to +5 % while the song plays
- **THEN** the fader stays under the pointer, the song speeds up smoothly and no silence or clicks are heard

### Requirement: Tempo-scaled live waveform
The live waveform of a deck SHALL show the time window in playing time, so a deck that plays faster shows its waveform squeezed and a slower deck shows it stretched, and its play head SHALL move at the deck's speed.

#### Scenario: Faster deck
- **WHEN** the window is 12 s and deck A plays at +8 %
- **THEN** lane A shows 12.96 s of the song and its beats sit closer together
