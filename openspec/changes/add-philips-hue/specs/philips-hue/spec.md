## ADDED Requirements

### Requirement: Pair with a Hue Bridge
The DJ SHALL be able to find a Hue Bridge, pair after pressing its link button and keep the keys in the OS keychain.

#### Scenario: Link button not pressed
- **WHEN** the bridge answers error 101
- **THEN** the app asks the DJ to press the link button and pair again

#### Scenario: Pairing and areas
- **WHEN** the bridge answers with app key and client key
- **THEN** the keys are kept and the entertainment areas with their channels are listed

### Requirement: Stream the show to Hue
With Hue enabled and an area chosen, the show SHALL stream the colours of the area's channels over DTLS-PSK as HueStream v2 messages, rendered with the DMX fixtures and their groups.

#### Scenario: Message layout
- **WHEN** channel 3 gets RGB (65535, 258, 0)
- **THEN** the message starts with "HueStream", version 2.0, the sequence number, RGB colour space, the area id, and ends with 3, FF FF, 01 02, 00 00

#### Scenario: DTLS handshake
- **WHEN** a bridge accepts the client key as pre-shared key
- **THEN** the stream connects and the bridge receives the frame

#### Scenario: Hue lamp in a group
- **WHEN** a Hue lamp and a DMX par share a group
- **THEN** both show the same colour
