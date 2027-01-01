## ADDED Requirements

### Requirement: Contiguous Han matching

Full-text search SHALL match each Han query word as a contiguous sequence of normalized characters within one searchable field, regardless of language hints or word boundaries.

#### Scenario: Mixed title

- **WHEN** a visible post is titled 御坂0x4e21新人报道
- **THEN** searching posts for 御坂 returns it under relevance and new sorting

#### Scenario: Separated characters

- **WHEN** a post contains only 御美坂 or has 御 at the end of its title and 坂 at the start of its body
- **THEN** searching for 御坂 excludes it

#### Scenario: Multiple Chinese words

- **WHEN** a visible post contains 支持中文全文搜索
- **THEN** searching for 中文搜索 matches 中文 and 搜索 independently and returns the post

### Requirement: Search across accessible communities

Post and comment searches with a nonblank term SHALL include accessible communities hidden from aggregate feeds. All and Local feeds SHALL retain their exclusions.

#### Scenario: Private community hidden from feeds

- **WHEN** an accepted follower searches for matching content in a hidden private community
- **THEN** the search returns it and the aggregate feed excludes it

#### Scenario: Pending membership

- **WHEN** a pending follower searches for matching content in a hidden private community
- **THEN** the search excludes it
