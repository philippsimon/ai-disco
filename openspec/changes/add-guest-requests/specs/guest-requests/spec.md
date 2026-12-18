## ADDED Requirements

### Requirement: Public guest page
The app SHALL serve a guest page and guest API on the remote server that need no password, expose only titles, artists and timing (no file paths or controls), and can be switched off by the DJ.

#### Scenario: Guests see what comes next
- **WHEN** a guest opens the guest page while music plays
- **THEN** it shows the current song and the next songs with their estimated start times

#### Scenario: Guest page switched off
- **WHEN** the DJ turns guest wishes off
- **THEN** the guest API answers that wishes are closed and accepts no wishes

### Requirement: Wishes for songs and styles
A guest SHALL be able to wish for a song or for a style given as genre or free text. The app SHALL limit each guest device to 3 open wishes and one wish per 20 seconds, and SHALL accept texts of 2 to 120 characters.

#### Scenario: Too many wishes
- **WHEN** a guest device with 3 open wishes sends another
- **THEN** the wish is refused with a message

### Requirement: Judge and schedule wishes
Each wish SHALL be matched against the library and judged for fit with the occasion and the songs around. A fitting wish SHALL be scheduled automatically when auto-accept is on: it is inserted after the next song and after earlier scheduled wishes, a song already upcoming is moved there instead of duplicated. A style wish SHALL schedule a short block of matching songs. A wish that does not fit SHALL wait for the DJ; a wish with no matching song SHALL be marked not found.

#### Scenario: Fitting song wish
- **WHEN** a guest wishes a song from the library that fits
- **THEN** it is inserted after the next song and the guest sees its estimated start

#### Scenario: Second wish queues behind the first
- **WHEN** two fitting wishes arrive one after the other
- **THEN** the second is inserted right after the first

#### Scenario: Unknown song
- **WHEN** no library song matches the wish
- **THEN** the wish is marked not found

### Requirement: DJ approval
The DJ SHALL see all wishes with guest name, text, matched songs, status and reason, and SHALL approve or reject waiting wishes in the desktop app and on the password-protected DJ remote. Approving SHALL schedule the matched songs like a fitting wish.

#### Scenario: Approve a style
- **WHEN** the DJ approves a waiting style wish
- **THEN** its songs are inserted as a block and the guest sees the wish as scheduled
