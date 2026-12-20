## MODIFIED Requirements

### Requirement: Release video
Every release SHALL get a tour video (MP4, 1920x1080, without sound) that shows the use cases as screen recordings of the real app with demo data: songs playing, lights moving, and the clicks and typing of each use case, on the desktop and on a phone. The app SHALL float next to a headline per use case and the camera SHALL fly in to each action. The video SHALL be attached to the GitHub release.

#### Scenario: Release published
- **WHEN** a release is published
- **THEN** `ai-disco-tour.mp4` is uploaded to that release

#### Scenario: Video on the website
- **WHEN** the website is deployed
- **THEN** it embeds the tour video recorded from the released app

#### Scenario: Guest wish in the video
- **WHEN** the wedding clip sends a wish from the phone
- **THEN** the wish appears in the desktop app and is approved there

## ADDED Requirements

### Requirement: Video linked at the top
The website SHALL link the tour video in its hero and its navigation, and the README SHALL link it in its top link row.

#### Scenario: Visitor opens the website
- **WHEN** the website has a tour video
- **THEN** the hero shows a "Watch the video" button that jumps to it
