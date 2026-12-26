# Proposal

## Why

Search currently matches text with `ILIKE '%...%'` on Postgres, backed by
`pg_trgm` indexes. It has no word segmentation and no relevance ranking. CJK
text is matched as raw substrings, multiple keywords must appear in order and
adjacent, and results come back in the listing's default order (Hot or New)
instead of by match quality. A Chinese user cannot get word-level matching or
have the best match ranked first.

## What Changes

- Add a new Rust crate (`crates/search`, `lemmy_search`) with a pluggable
  analyzer pipeline. It normalizes text (Unicode NFKC, case, full-width and
  half-width forms) and segments by script and language. The default backend is
  `charabia` for search-quality multilingual segmentation (Chinese via Jieba,
  Japanese and Korean via Lindera), with a script-aware n-gram fallback for
  languages it does not cover.
- Add a Postgres search index for posts, comments, communities, persons, and
  multi-communities. A new `search_document` table stores tokenized text, a
  generated `tsvector` column, a GIN index, and a `tokenizer_version`.
  Tokenization runs in Rust at write time; matching (`@@`) and scoring
  (`ts_rank_cd`) run in Postgres.
- Keep the index in sync on create, update, and upsert paths (including
  ActivityPub and Discourse import) inside the same transaction, and add a
  backfill command for existing rows.
- Add a search sort option (`SearchSortType`). Relevance is the default when
  a text search term is present, with explicit `new`, `old`, `top`, `hot`,
  and `active` overrides. Relevance ordering paginates over a
  `(rank, id)` cursor.
- **BREAKING**: `/search` and list endpoints that accept `search_term` now
  order by relevance when a search term is supplied and no explicit sort is
  requested. Cursor tokens for relevance ordering use a new format.
- Identifier lookups (admin username and email search, instance domain search)
  stay on the existing substring path.

## Capabilities

### New Capabilities

- `fulltext-search`: analyzer behavior, indexed fields per content type,
  relevance scoring, sort selection, pagination, preservation of existing
  tenant and visibility filters, and backfill and reindex behavior.

### Modified Capabilities

None.

## Impact

- New crate `crates/search` (`lemmy_search`) with a `charabia` dependency.
- New Diesel migration and `crates/db_schema_file/src/schema.rs` table for the
  search index.
- Write paths in `crates/db_schema/src/impls/{post,comment,community,person,multi_community}.rs`
  and `discourse_import.rs`.
- Query builders in `crates/db_views/{post,comment,community,person,site,person_saved_combined}`.
- API types and handlers in `crates/db_views/site/src/api.rs`,
  `crates/api/api/src/federation/search.rs`, and `list_*.rs`.
- New `SearchSortType` enum exported through `db_schema_file`.
- Rank-tuple cursor support in `crates/diesel_utils/src/pagination.rs`.
- Tests for tokenizer behavior, search queries, sorting, and backfill.
