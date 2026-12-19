## ADDED Requirements

### Requirement: Never blocks
The desktop window SHALL keep reacting to input while the engine works:
no command from the UI SHALL run on the UI thread.

#### Scenario: Busy engine
- **WHEN** a command waits for slow disk access or a busy engine
- **THEN** other buttons and closing the window still work

### Requirement: Opens maximised
The main window SHALL open maximised, filling the screen while keeping its
title bar.

#### Scenario: Start the app
- **WHEN** the DJ starts the app
- **THEN** the window fills the screen
