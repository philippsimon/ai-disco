## ADDED Requirements

### Requirement: Essentials first
The desktop app SHALL open on a music view that shows only what a DJ needs
during a party: the song playing now with its transport controls, the
playlist, guest wishes and a way to add music (AI playlist or library).
Set-up forms SHALL NOT be part of this view.

#### Scenario: First look
- **WHEN** the DJ opens the app
- **THEN** now playing, the playlist and the guest wishes are visible without any click

### Requirement: One settings menu
All set-up SHALL live in one settings view with named sections: AI provider
and API keys, phone remote with QR code and password, guest wishes with QR
code, lights and DMX, video screens, event images and language.

#### Scenario: Change the AI key
- **WHEN** the DJ opens Settings and chooses the AI section
- **THEN** the provider and key forms are shown there and nowhere on the music view

#### Scenario: AI not ready
- **WHEN** no AI provider is ready and the DJ looks at the AI playlist card
- **THEN** the card says so and offers a link to the AI settings

### Requirement: Fits the window
The desktop window SHALL never scroll horizontally. The layout SHALL adapt
to the window width (three, two or one column) and long titles SHALL be
shortened with an ellipsis instead of widening the layout.

#### Scenario: Laptop window
- **WHEN** the window is 1024 × 700 px
- **THEN** the whole playlist row with its buttons is visible without horizontal scrolling

#### Scenario: Narrow window
- **WHEN** the window is narrower than 820 px
- **THEN** the cards are stacked in one column and the page scrolls vertically only
