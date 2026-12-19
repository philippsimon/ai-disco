## ADDED Requirements

### Requirement: Announcements
The DJ SHALL be able to keep a list of announcements with a name, a text and an optional local time, and SHALL be able to let the AI write the text from the name and the occasion in the app language.

#### Scenario: AI writes the dinner announcement
- **WHEN** the DJ presses "Write with AI" on an announcement named "Dinner"
- **THEN** its text is replaced by a short announcement written for the occasion

### Requirement: Speaking an announcement
While an announcement is spoken the music SHALL duck to the configured level, the lights SHALL dim without strobe and the screens SHALL show its text; afterwards everything SHALL return to normal.

#### Scenario: Speak now
- **WHEN** the DJ presses "Speak now"
- **THEN** the music ducks, the screens show the text, and after speaking the music returns to full level

### Requirement: Scheduled announcements
An announcement with a time SHALL be spoken once when that time is reached (or up to 10 minutes later if the app was busy) and not again.

#### Scenario: Dinner at 19:30
- **WHEN** the clock reaches 19:31 and the dinner announcement at 19:30 was not spoken
- **THEN** it is spoken and marked as spoken
