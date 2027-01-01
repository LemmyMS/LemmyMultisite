## Why

Searching for 御坂 returned no posts. Post 64 has the title 御坂0x4e21新人报道. Its index contains 御 坂. PostgreSQL matched the adjacent pair but missed the single lexeme 御坂.

## What Changes

Use consistent Han character boundaries for indexing and querying. Match each word in order, even inside names. Separate query words may occur apart. Rebuild stale entries through the existing backfill.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `fulltext-search` requires contiguous Han matches across word boundaries.

## Impact

The shared Rust analyzer affects all five indexed content types. Operators must refresh existing indexes after upgrading.

Explicit post and comment searches include accessible communities hidden from aggregate feeds.
