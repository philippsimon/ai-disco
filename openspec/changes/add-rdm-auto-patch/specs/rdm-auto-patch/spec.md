## ADDED Requirements

### Requirement: Find fixtures by RDM
The app SHALL search the DMX line for RDM fixtures over Art-Net or an ENTTEC DMX USB Pro and list each with its name, model, channel count, personality and DMX start address; outputs without RDM SHALL say so.

#### Scenario: Search
- **WHEN** the DJ searches with an ENTTEC DMX USB Pro connected to two pars and a moving head
- **THEN** the light settings list the three fixtures with their models and addresses

#### Scenario: Output without RDM
- **WHEN** the output is sACN or Open DMX and the DJ searches
- **THEN** the app says that this output cannot do RDM

### Requirement: Flash a found fixture
The DJ SHALL be able to make a found fixture flash (RDM identify) to see which one it is; only one fixture SHALL flash at a time.

#### Scenario: Identify
- **WHEN** the DJ presses "Flash" on a found fixture while another flashes
- **THEN** the other one stops and the chosen one flashes

### Requirement: Auto-patch
The app SHALL patch all found fixtures at once: a fixture keeps its address when it is free, otherwise it moves by RDM to the first free address of its universe; each gets a fixture type with its channel count (by RDM model, then by name, else a new generic type); fixtures already patched at a found fixture's address stay as they are.

#### Scenario: Clashing addresses
- **WHEN** two found pars both start at address 28 and the DJ patches
- **THEN** one keeps 28, the other is moved to a free address, and no two fixtures share channels

#### Scenario: Imported type
- **WHEN** the DJ imported the fixture from the Open Fixture Library and the device reports that RDM model
- **THEN** auto-patch uses the imported type
