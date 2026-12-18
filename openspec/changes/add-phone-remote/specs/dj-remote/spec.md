## ADDED Requirements

### Requirement: Password required
Every remote control and state endpoint SHALL require a session token obtained with the DJ password. Without a password set in the desktop app, login SHALL be refused. Passwords SHALL be stored only salted and hashed and SHALL have at least 4 characters.

#### Scenario: No password set
- **WHEN** a phone tries to log in before the DJ set a password
- **THEN** login is refused with a hint to set a password in the desktop app

#### Scenario: Wrong password
- **WHEN** a phone logs in with a wrong password
- **THEN** it gets no token and the state endpoint stays locked

#### Scenario: Password change logs out
- **WHEN** the DJ changes the password
- **THEN** all phones that were logged in must log in again

### Requirement: Remote controls
A logged-in phone SHALL see the playlist, the playing song with progress, and the start time of each upcoming song, updated live, and SHALL be able to pause/resume, fade to the next song, and fade or cut to any song.

#### Scenario: Invalid song
- **WHEN** the phone asks to switch to a position that is not in the playlist
- **THEN** the request fails with an error and playback is unchanged

### Requirement: Easy connection
The desktop app SHALL show the remote's LAN address as text and QR code.

#### Scenario: QR code
- **WHEN** the DJ opens "Phone remote" in the desktop app
- **THEN** a QR code with the remote URL is shown
