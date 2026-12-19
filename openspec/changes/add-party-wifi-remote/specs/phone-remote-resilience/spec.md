## ADDED Requirements

### Requirement: Reconnect after Wi-Fi drops
The DJ remote SHALL reconnect by itself after the connection drops, with
increasing waits, and at once when the phone is online or visible again.
While disconnected it SHALL show the last known playlist and say that it is
reconnecting.

#### Scenario: Connection drops
- **WHEN** the live connection of a logged-in remote closes
- **THEN** the remote shows a reconnecting note and the last playlist it saw

#### Scenario: Back-off
- **WHEN** reconnecting fails repeatedly
- **THEN** the waits grow 1, 2, 4, 8 seconds up to 15 seconds

### Requirement: Guest QR code on screens
Video screens SHALL show a large QR code for the guest wish page when the
DJ switched it on and guests may send wishes.

#### Scenario: QR code switched on
- **WHEN** the setting is on and guest wishes are enabled
- **THEN** screens receive the guest page URL and its QR code

#### Scenario: QR code off
- **WHEN** the setting is off
- **THEN** screens receive no QR code

### Requirement: Local name
The app SHALL announce itself on the local network as `ai-disco.local`
when the network allows it, and SHALL keep working by IP address when it
does not.

#### Scenario: Name shown
- **WHEN** the announcement succeeded
- **THEN** the remote settings show `http://ai-disco.local:<port>/` next to the IP address
