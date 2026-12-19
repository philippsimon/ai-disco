## ADDED Requirements

### Requirement: Templates for typical rigs
The app SHALL offer templates for typical mobile-DJ rigs whose fixtures have placements and groups, fit into their universe without overlapping, and only name groups the template defines.

#### Scenario: T-bar template
- **WHEN** the DJ adds the T-bar template
- **THEN** two pars and two moving heads are patched, the heads left and right mirrored against each other

### Requirement: Combine templates
Adding a template SHALL append its fixtures after the existing ones and rename groups whose names are taken.

#### Scenario: Same template twice
- **WHEN** the DJ adds the T-bar template twice
- **THEN** eight fixtures are patched without overlap and the second set uses groups such as "Heads left 2", still linked to each other
