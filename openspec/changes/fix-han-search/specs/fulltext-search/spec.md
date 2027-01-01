## ADDED Requirements

### Requirement: Contiguous Han matching

Full-text search SHALL match each uninterrupted Han query run as a contiguous sequence of normalized characters within one searchable field, regardless of language hints or word boundaries.

#### Scenario: Mixed title

- **WHEN** a visible post is titled 御坂0x4e21新人报道
- **THEN** searching posts for 御坂 returns it under relevance and new sorting

#### Scenario: Separated characters

- **WHEN** a post contains only 御美坂 or has 御 at the end of its title and 坂 at the start of its body
- **THEN** searching for 御坂 excludes it
