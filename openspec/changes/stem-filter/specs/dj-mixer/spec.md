## ADDED Requirements

### Requirement: Stem filter
Each deck's filter knob SHALL offer a choice of filter type, picked from a menu on its FILTER label: low/high-pass filter or stem filter. The stem filter SHALL turn the vocals down when turned left and the instruments when turned right, down to silence at the end, and show only its value (−100 % … +100 %).

#### Scenario: Turning the stem filter left
- **WHEN** deck B's filter type is stem and the DJ turns its filter knob to −40 %
- **THEN** the vocals of deck B play at 60 %, the instruments stay, and the vocals button loses colour saturation

#### Scenario: Next song on the deck
- **WHEN** a new song loads onto a deck whose filter type is stem
- **THEN** its filter knob is a stem filter too

#### Scenario: DJ controller
- **WHEN** the DJ turns the Inpulse filter knob of a deck with the stem filter
- **THEN** it moves the stem filter
