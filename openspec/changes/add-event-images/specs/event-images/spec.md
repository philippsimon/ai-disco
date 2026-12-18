## ADDED Requirements

### Requirement: Event image library
The DJ SHALL add PNG, JPEG, WebP and GIF images of at most 25 MB to the app, which stores a copy in its config folder and keeps the list across restarts. Each image SHALL have a list of tags and a priority from 0 to 5 (new images: 3) that the DJ can change, and the DJ SHALL be able to remove images. Adding the same picture twice SHALL keep one entry.

#### Scenario: Add and tag a logo
- **WHEN** the DJ adds `logo.png`, tags it `chorus` and sets priority 5
- **THEN** the image list shows the logo with that tag and priority after a restart

#### Scenario: Unsupported file
- **WHEN** the DJ adds a text file
- **THEN** the app refuses it with a message and keeps the other files of the same selection

### Requirement: Priority decides how often and how big
The show SHALL choose at most one image per song section, deterministically from the track, the section and the image list. Images with priority 0 SHALL never be chosen, an image's chance SHALL grow with its priority, and some sections SHALL stay without image. Priority 4 and 5 images SHALL be shown big, lower ones small.

#### Scenario: Higher priority appears more often
- **WHEN** one image has priority 5 and another priority 1
- **THEN** over a night the priority 5 image appears many times more often

### Requirement: Tags decide where images fit
Images with moment tags (`intro`, `verse`, `chorus`, `break`, `outro`, `calm`, `party`) SHALL only appear in matching moments. A tag matching the song's genre SHALL make an image more likely.

#### Scenario: Chorus-only image
- **WHEN** an image is tagged `chorus`
- **THEN** it never appears during a verse

### Requirement: Watermark logo
An image tagged `watermark` with priority above 0 SHALL be shown permanently in a screen corner instead of in the per-section choice; with several, the one with the highest priority.

#### Scenario: Corner logo
- **WHEN** the DJ tags the company logo `watermark`
- **THEN** every screen with visuals shows it in a corner during the whole show

### Requirement: Lights in the image colours
While an image is chosen, the light show SHALL use the image's dominant saturated colours (up to three) instead of the song colours, unless the DJ turned this off.

#### Scenario: Red and blue logo
- **WHEN** a red-blue logo is chosen for a chorus
- **THEN** the fixtures alternate red and blue during that chorus

### Requirement: Images on screens
Screens showing visuals SHALL draw the chosen image and the watermark on top of the visuals, the same on all screens, and SHALL load image files only with the screen key.

#### Scenario: Image on a video wall
- **WHEN** an image is chosen while a screen shows visuals
- **THEN** the screen shows it centred (big) or in a corner (small), pulsing with the beat
