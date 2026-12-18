## ADDED Requirements

### Requirement: Marketing README
The repository README SHALL present the product to new users first (pitch, features with their status, use cases, screenshots, how to get it) and keep contributor information below that.

#### Scenario: Visitor opens the repository
- **WHEN** someone opens the repository on GitHub
- **THEN** the README shows what AI Disco does, which features are available or planned, and links to the website and the latest release

### Requirement: Project website
The project SHALL publish a website on GitHub Pages that presents the features and use cases and explains, step by step, how to use the app and the phone remote. The site copy SHALL come from one content file shared with the tour video.

#### Scenario: Release published
- **WHEN** a release is published
- **THEN** the Pages workflow rebuilds the website from the release tag with fresh screenshots and deploys it; commits to `main` between releases do not change the website

#### Scenario: Feature status
- **WHEN** a feature in the content file is marked `planned` or `in-progress`
- **THEN** the website labels it as coming soon instead of presenting it as available

### Requirement: Automatic screenshots
Screenshots SHALL be captured from the real desktop and remote UIs, running in a headless browser with mocked engine responses, for every scene of the tour file. Demo data SHALL contain no copyrighted titles, audio, lyrics or artwork.

#### Scenario: UI changes
- **WHEN** a UI component changes and the site is rebuilt
- **THEN** the screenshots show the changed UI without manual work

#### Scenario: Scene step fails
- **WHEN** a scene's click or wait step does not find its element
- **THEN** the capture logs a warning, takes the screenshot anyway and the site still deploys

### Requirement: Release video
Every release SHALL get a tour video (MP4, 1280x720) that walks through the features and use cases with captions, built from the same tour scenes and screenshots, and attached to the GitHub release.

#### Scenario: Release published
- **WHEN** release-please creates a release
- **THEN** `ai-disco-tour.mp4` is uploaded to that release

#### Scenario: Video on the website
- **WHEN** the website is deployed
- **THEN** it embeds the tour video rendered from the current `main`
