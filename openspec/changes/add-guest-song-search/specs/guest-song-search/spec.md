## ADDED Requirements

### Requirement: Song suggestions while typing
The guest page SHALL show song suggestions while a guest types a song wish:
songs from the library first, then YouTube videos when the DJ set a YouTube
key, otherwise songs from the iTunes catalogue.

#### Scenario: Library song
- **WHEN** a guest types "danc que" and "ABBA – Dancing Queen" is in the library
- **THEN** that song is the first suggestion, marked as in the DJ's music

#### Scenario: Short input
- **WHEN** a guest has typed one letter
- **THEN** no search runs

### Requirement: Check before picking
The guest page SHALL let a guest open a suggestion and see its YouTube
video in the embedded player, or a short audio preview, with album, year and
length when known, before picking it.

#### Scenario: Pick a video
- **WHEN** a guest opens a YouTube suggestion and taps "Yes, this one"
- **THEN** the wish is sent with that video and its title and artist

### Requirement: Picked songs are trusted only after checks
The engine SHALL accept a guest's pick only if a library pick names a
library song and a YouTube pick has a valid video id, and SHALL use a picked
library song as the wish's song.

#### Scenario: Unknown library id
- **WHEN** a pick names a track id that is not in the library
- **THEN** the wish is stored as plain text without the pick

### Requirement: Kiosk mode
The guest page SHALL offer a mode for a shared computer (`?kiosk=1`) that
uses the whole screen, remembers no guest name and starts fresh for the next
guest after a wish.

#### Scenario: Next guest
- **WHEN** a guest sent a wish in kiosk mode
- **THEN** a few seconds later the form is empty and the next wish counts for a new guest

### Requirement: Download link for missing songs
The desktop wishes panel SHALL offer an Amazon digital music link for a song
wish that is not in the library, in the Amazon store of the app language.

#### Scenario: German app
- **WHEN** the app language is German
- **THEN** the link opens a digital music search on amazon.de

### Requirement: Kiosk languages
The kiosk link SHALL let the DJ choose the languages offered; with two or
more, every new guest first picks one of them on a start screen, and the
language menu only lists them.

#### Scenario: Start screen
- **WHEN** the kiosk link has `langs=de,en`
- **THEN** the page starts with buttons for English and Deutsch and returns to them for the next guest

### Requirement: Kiosk cart
In kiosk mode the guest page SHALL collect song wishes in a list of up to
five and send them only when the guest sends the list; the engine SHALL
accept such a list at once.

#### Scenario: Two songs
- **WHEN** a kiosk guest adds two songs and taps "Send 2 wishes"
- **THEN** both wishes are stored for the same guest in one request

### Requirement: Tablets
The guest page SHALL be usable on tablets upright and sideways without
horizontal scrolling, and an app installed from the kiosk link SHALL keep
its kiosk options.

#### Scenario: Android tablet sideways
- **WHEN** the kiosk page runs on a 1280×800 screen
- **THEN** the wish form and the playlist sit side by side without horizontal scrolling
