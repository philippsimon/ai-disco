## ADDED Requirements

### Requirement: Optional occasion
The occasion SHALL be optional. Without one, the AI SHALL plan the best varied playlist the library allows, with the requested length.

#### Scenario: Plan without occasion
- **WHEN** the DJ leaves the occasion empty and chooses "Plan playlist"
- **THEN** the app plans a playlist from the library without asking for an occasion

#### Scenario: Prompt without occasion
- **WHEN** the occasion is empty or only spaces
- **THEN** the prompt asks for the best playlist from the library and contains no "Occasion:" line
