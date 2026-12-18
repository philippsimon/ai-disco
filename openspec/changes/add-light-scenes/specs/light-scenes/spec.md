## ADDED Requirements

### Requirement: Preview without hardware
The Lights view SHALL show a stage preview of all fixtures, with lasers drawing their current figure, both live and for any song without playing it or sending DMX.

#### Scenario: No interface connected
- **WHEN** the DMX output is off and the DJ opens a song in the scene editor
- **THEN** the preview shows the song's looks and figures at the chosen time

### Requirement: Scene approval and AI changes
The DJ SHALL approve a song's scene for the current rig, withdraw the approval, ask the AI for a new scene, or describe a change in words that the AI applies to the scene. Approved scenes SHALL NOT be replaced automatically.

#### Scenario: Change request
- **WHEN** the DJ asks "lasers off in the intro"
- **THEN** the AI gets the current scene, earlier requests and the request, and the new scene is saved as a draft with the request in its history

#### Scenario: Approve
- **WHEN** the DJ approves a draft scene
- **THEN** the song file stores it as approved and the show uses it

### Requirement: Song database
The app SHALL keep one human-readable YAML file per song with its tags, tempo, sections, the DJ's notes and its light scenes per rig, and SHALL keep the DJ's edits to notes and scenes.

#### Scenario: Notes edited by hand
- **WHEN** the DJ writes notes into a song file and the song is analysed again
- **THEN** the notes are still there

### Requirement: Adapt scenes to a new rig
When a song has an approved scene for an earlier rig and none for the current rig, the app SHALL offer to adapt it with the AI, using the descriptions of both rigs; the result SHALL be a draft to preview and approve.

#### Scenario: Rig changed
- **WHEN** the DJ renames or replaces fixtures
- **THEN** songs with approved scenes for the earlier rig are listed for adapting
