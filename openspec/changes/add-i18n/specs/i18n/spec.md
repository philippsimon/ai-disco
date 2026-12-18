## ADDED Requirements

### Requirement: Offered languages
The desktop app, the phone remote and the website SHALL be available in English (base), German, French, Spanish, Brazilian Portuguese, Italian and Arabic, with every interface text translated.

#### Scenario: Missing translation
- **WHEN** a new interface text is added in English only
- **THEN** the type check (apps) or `scripts/site/i18n.mjs` (website) fails

#### Scenario: Placeholders kept
- **WHEN** a translation drops or renames a `{placeholder}` of the English text
- **THEN** the i18n unit test or `scripts/site/i18n.mjs` fails

### Requirement: Language choice
Each UI SHALL start in the language saved on the device, otherwise in the best match for the browser or OS languages (exact tag, then base language, any Portuguese as Brazilian Portuguese), otherwise English. A language picker SHALL switch the language at once and remember the choice. On the website a `?lang=` parameter SHALL take precedence.

#### Scenario: Browser language
- **WHEN** a phone with the system language `de-AT` opens the remote for the first time
- **THEN** the remote is shown in German

#### Scenario: Unsupported language
- **WHEN** the browser prefers only Japanese
- **THEN** the UI is shown in English

#### Scenario: Link to a language
- **WHEN** someone opens the website with `?lang=fr`
- **THEN** the website is shown in French

### Requirement: Right-to-left layout
In Arabic, the document direction SHALL be right to left and layouts SHALL mirror.

#### Scenario: Arabic
- **WHEN** the user picks Arabic
- **THEN** `<html>` has `lang="ar"` and `dir="rtl"` and the text starts on the right
