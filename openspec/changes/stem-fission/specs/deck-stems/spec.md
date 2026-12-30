## ADDED Requirements

### Requirement: Stem model that needs a GPU
The engine SHALL offer Stem Fission as a stem model only on a computer with a suitable GPU and SHALL run it on that GPU, never on the CPU. The settings SHALL show the model greyed out with the reason where no suitable GPU is found.

#### Scenario: No suitable GPU
- **WHEN** the DJ opens the stem settings on a computer without a suitable GPU
- **THEN** Stem Fission is greyed out, cannot be picked and says that no suitable GPU was found

#### Scenario: GPU found
- **WHEN** the DJ picks Stem Fission on a computer with a suitable GPU
- **THEN** the GPU runtime and the model are downloaded once and the songs are separated on the GPU
