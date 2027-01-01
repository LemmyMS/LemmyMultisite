# fulltext-search Specification

## Purpose

Provide word-aware full-text search over posts, comments, communities, persons,
and multi-communities, with language-extensible tokenization and relevance
ranking backed by Postgres.

## Requirements

### Requirement: Language-aware tokenization
The system SHALL normalize searchable text for compatibility equivalence, case,
and full-width and half-width forms, then segment it into word-level tokens
according to script and language. Text in scripts without word separators SHALL
be segmented into words. A search query and an index entry SHALL be tokenized by
the same analyzer version when they are compared.

#### Scenario: Chinese substring search
- **WHEN** a post body contains "支持中文全文搜索" and a user searches "中文搜索"
- **THEN** the post is returned

#### Scenario: Multi-keyword search ignores word order
- **WHEN** a post body contains "搜索中文" and a user searches "中文 搜索"
- **THEN** the post is returned

#### Scenario: Mixed scripts and character width
- **WHEN** a community title contains "ＡＢＣ中文" and a user searches "abc 中文"
- **THEN** the community is returned

#### Scenario: Case-insensitive alphabetic match
- **WHEN** a comment contains "Rust Fulltext" and a user searches "rust"
- **THEN** the comment is returned

### Requirement: Indexed content types and fields
The search index SHALL cover post title, body, and alt text; comment content;
community name, title, summary, and sidebar; person name, display name, and
bio; and multi-community name, title, summary, and sidebar. When a request asks
for title-only search, only title or name fields SHALL participate in matching.

#### Scenario: Field coverage per content type
- **WHEN** a search term appears in a post body, a comment content, a community
  sidebar, a person bio, or a multi-community summary
- **THEN** the corresponding item is returned

#### Scenario: Title-only search excludes body
- **WHEN** a term appears only in a post body and the request sets title-only
- **THEN** the post is not returned

#### Scenario: Alt text is searchable
- **WHEN** a term appears only in a post's alt text and the request is not
  title-only
- **THEN** the post is returned

### Requirement: Transactional index synchronization
Creating, updating, or upserting a searchable record SHALL update its index
entry in the same database transaction, including records created through
ActivityPub federation and Discourse import. Removing a record SHALL remove its
index entry.

#### Scenario: New content is immediately searchable
- **WHEN** a post is created and the create call succeeds
- **THEN** an immediate search for a word in the post returns it

#### Scenario: Edit refreshes index
- **WHEN** a comment is edited so that an old word is replaced
- **THEN** searching the old word no longer returns the comment and searching the
  new word returns it

#### Scenario: Federated and imported content is indexed
- **WHEN** a post or comment is received over federation or created by Discourse
  import
- **THEN** searching its text returns it

#### Scenario: Removed record has no index entry
- **WHEN** a post is hard deleted or purged
- **THEN** its index entry is removed

### Requirement: Relevance ordering
Search results SHALL be ordered by a relevance score derived from term
frequency, proximity, and field weight, with title or name matches weighted
above body matches. Equal scores SHALL be ordered by publication time descending,
then identifier descending.

#### Scenario: Title match outranks body match
- **WHEN** two posts match the same term, one in its title and one only in its
  body
- **THEN** the title match appears first

#### Scenario: Stronger match outranks weaker match
- **WHEN** two posts have the term in their body, one repeated several times and
  one once
- **THEN** the repeated occurrence ranks first

#### Scenario: Deterministic tie break
- **WHEN** two results have equal relevance
- **THEN** the newer publication time appears first, and equal times fall back
  to the higher identifier first

### Requirement: Sort selection and default
Search endpoints SHALL accept an optional sort selection. When a search term is
present and no sort is requested, results SHALL use relevance ordering. Explicit
overrides SHALL include new, old, top, hot, and active where the content type
supports them, and relevance SHALL remain selectable explicitly. When relevance
is requested without a search term, the endpoint SHALL use the content type's
default ordering.

#### Scenario: Default is relevance
- **WHEN** a user sends a search request with a search term and no sort
- **THEN** results are ordered by relevance

#### Scenario: Explicit new overrides relevance
- **WHEN** a search request supplies a search term and sort "new"
- **THEN** results are ordered by publication time descending

#### Scenario: Explicit top overrides relevance
- **WHEN** a search request supplies a search term and sort "top"
- **THEN** results are ordered by score descending

#### Scenario: Relevance without search term
- **WHEN** a list request supplies sort "relevance" and no search term
- **THEN** the endpoint returns results in the content type's default ordering

### Requirement: Cursor pagination
Relevance-ordered search results SHALL support cursor pagination without
duplicates or gaps. The cursor SHALL carry the relevance score and record
identifier needed to resume ordering. Cursor behavior for non-relevance sorts
SHALL remain unchanged.

#### Scenario: Walk pages without duplicates
- **WHEN** a relevance-ordered search has more results than the page limit and
  the client follows next-page cursors
- **THEN** every matching result appears exactly once across the pages

#### Scenario: Previous page works
- **WHEN** a client requests the previous page from a returned page cursor
- **THEN** the preceding results are returned in the same relevance order

### Requirement: Visibility and tenant scope preserved
Full-text search SHALL apply the same tenant scoping and visibility filtering as
the existing search, including private instance, banned community, blocked
person or instance, NSFW, language, read, and hidden filters. The search index
SHALL NOT make content visible that those filters exclude.

#### Scenario: Tenant isolation
- **WHEN** a post belongs to another site's local community
- **THEN** searching from the current site does not return it

#### Scenario: Banned community content hidden
- **WHEN** a community is banned on the current site and a non-administrator
  searches for text from one of its posts
- **THEN** the post is not returned

#### Scenario: NSFW and visibility filters respected
- **WHEN** a matching post is NSFW and the requester has not enabled NSFW content
- **THEN** the post is not returned

#### Scenario: Soft-deleted content excluded
- **WHEN** a matching post or comment is marked deleted or removed and the
  requester is not an administrator
- **THEN** the record is not returned

### Requirement: Backfill and tokenizer versioning
Each index entry SHALL record the tokenizer version that produced it. The system
SHALL provide an idempotent backfill or reindex operation for existing records
that runs in batches and can resume. Entries whose tokenizer version differs
from the current analyzer SHALL be reindexed.

#### Scenario: Backfill existing content
- **WHEN** the backfill operation runs on a database with existing posts and
  comments
- **THEN** those records become searchable through full-text search

#### Scenario: Rerun is idempotent
- **WHEN** the backfill operation runs again after a completed pass
- **THEN** entries already at the current tokenizer version are skipped and no
  duplicate rows are created

#### Scenario: Tokenizer upgrade triggers reindex
- **WHEN** the analyzer version increases and the backfill runs
- **THEN** entries with an older tokenizer version are reindexed

### Requirement: Identifier lookups unchanged
Administrative identifier searches for local users by username or email and
instance domain searches SHALL keep case-insensitive substring matching and are
not required to use the full-text index.

#### Scenario: Admin partial email search
- **WHEN** a site administrator searches with a fragment of a local user's email
- **THEN** the matching local user is returned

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
