## ADDED Requirements

### Requirement: Stem model that needs a GPU
The engine SHALL offer Stem Fission as a stem model only on a computer with a suitable GPU and SHALL run it on that GPU, never on the CPU. The settings SHALL show the model greyed out with the reason where no suitable GPU is found.

#### Scenario: No suitable GPU
- **WHEN** the DJ opens the stem settings on a computer without a suitable GPU
- **THEN** Stem Fission is greyed out, cannot be picked and says that no suitable GPU was found

#### Scenario: GPU found
- **WHEN** the DJ picks Stem Fission on a computer with a suitable GPU
- **THEN** the GPU runtime and the model are downloaded once and the songs are separated on the GPU

### Requirement: Stem models on the graphics card
Where the computer has a suitable graphics card, the engine SHALL run SCNet, SCNet-large and HT-Demucs on it unless the user turns that off, and SHALL go on with the CPU when the card fails.

#### Scenario: Card fails
- **WHEN** a song cannot be separated on the graphics card with SCNet, SCNet-large or HT-Demucs
- **THEN** the song is separated on the CPU, and so are the next ones until the stem settings change

### Requirement: Stem benchmark
The app SHALL measure how long the chosen stem models take for a song the user picks, on the CPU and on the graphics card, and show the time for the whole song. The benchmark SHALL go before other separations, can be stopped, and its last result SHALL be kept.

#### Scenario: Compare with a song
- **WHEN** the user picks a song and models and starts the comparison
- **THEN** each model separates 30 seconds of the song on every device it can run on, and the time scaled to the whole song appears as soon as it is measured
