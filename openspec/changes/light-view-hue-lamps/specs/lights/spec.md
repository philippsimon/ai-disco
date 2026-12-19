## ADDED Requirements

### Requirement: Lights view with live and preview
The desktop app SHALL have a Lights tab between Music and Settings with the style list, the stage, presets, live buttons, the show master and the scene of the song, and a clear switch between Live and Preview.

#### Scenario: Change the style live
- **WHEN** the Lights tab shows Live and the DJ clicks a style
- **THEN** the show changes to that style, blending colours, brightness and pan/tilt over two bars of the song

#### Scenario: Try a style in the preview
- **WHEN** the DJ switches to Preview, picks a song and position and clicks a style
- **THEN** the stage shows that style for the song with a yellow frame and a notice that the lamps keep playing the live show, and nothing is sent to the lamps until the DJ presses "Use this style live"

#### Scenario: Settings only
- **WHEN** the DJ opens Settings › Lights
- **THEN** it shows the light settings only, without preview, style picker, live buttons or preset buttons

### Requirement: Pick Philips Hue lamps
The DJ SHALL pick Hue lamps by room, zone or single lamp, and every picked lamp SHALL play in the show and the preview.

#### Scenario: Pick a room
- **WHEN** the DJ ticks a room in the Hue settings
- **THEN** all its lamps join the show; lamps that can stream go into the app's own entertainment area and play in time, the others follow slowly with soft fades

#### Scenario: Lamps of every kind
- **WHEN** a picked lamp has no colour
- **THEN** a white-ambiance lamp gets the white tone that fits the colours (warm for reds, cool for blues) and a white lamp gets the brightness only

#### Scenario: Soft Hue lamps
- **WHEN** the show flashes for a moment
- **THEN** Hue lamps ease towards the look instead of blinking, unless "follow every flash" is on

#### Scenario: Hue lamps in the preview
- **WHEN** Hue lamps play in the show
- **THEN** the stage preview shows every Hue lamp by name in a row below the stage, slow lamps with a dashed ring

### Requirement: Brightness limit per lamp
Every DMX fixture and Hue lamp SHALL have a maximum brightness that nothing in the show exceeds.

#### Scenario: Preset under a limit
- **WHEN** a lamp is limited to 40 % and the DJ picks the White preset
- **THEN** the lamp shines at no more than 40 %

### Requirement: One overview of lamps and effect devices
Settings › Lights SHALL list DMX fixtures and Hue lamps in one table with type, connection, group and maximum brightness, filterable by DMX, Hue and effects.

#### Scenario: Limit a Hue lamp in the overview
- **WHEN** the DJ moves the brightness slider of a Hue lamp in the table to 30 %
- **THEN** the lamp is limited to 30 % and keeps the limit when the picked lamps change
