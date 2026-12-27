# Design

## Context

See proposal.md for the motivation. Current behavior that shapes this design:

- `fuzzy_search` in `crates/diesel_utils/src/utils.rs` escapes `%`, `_`, and
  `\`, replaces spaces with `%`, and wraps the result in `%`. Query builders in
  `crates/db_views/*` apply it with `ILIKE`. GIN trigram indexes were added by
  `migrations/2023-07-24-232635_trigram-index` and extended by later migrations.
  No `tsvector`, `tsquery`, or `ts_rank` usage exists in the repository.
- `crates/api/api/src/federation/search.rs` fans a query out to
  `PostQuery`, `CommentQuery`, `PersonQuery`, `CommunityQuery`, and
  `MultiCommunityQuery`, and packs the five sub-cursors into a comma-separated
  string. Other endpoints also accept `search_term`.
- Pagination uses `i_love_jesus::PaginatedQueryBuilder` (0.3.0).
  `PaginationCursorConversion` turns a cursor into a `PaginatedType` row, and
  `then_order_by` adds both the SQL ordering key and a tuple comparison via
  `CursorKey<C>`. `PostView::list_read` already uses a synthetic cursor type
  (`PostViewDummy`) with custom keys.
- Writes funnel through `Post::{create,update,upsert_apub}`,
  `Comment::{create,update,upsert_apub}`, and the community, person, and
  multi-community impls. `discourse_import.rs` calls the same create methods.
  `MediaReference::sync_post_all_sites` shows the existing pattern of updating
  derived data inside the same transaction.
- `post.language_id` and `comment.language_id` are non-null. Communities and
  persons carry multiple languages or none.
- Hard deletes exist in `crates/db_schema/src/impls/presence.rs`
  (`delete_post_for_site`, `delete_comment_for_site`, and peers) and through
  `Crud::delete`.
- The stack runs standard Postgres 18 (alpine in docker compose) and already
  uses `pg_trgm`. No third-party search extension is assumed.
- `unicode-normalization` and `unicode-segmentation` are already in the
  lockfile. `charabia` is not.

## Goals / Non-Goals

**Goals:**

- Word-level matching and relevance ordering across all five content types.
- Chinese as a first-class language, with Japanese, Korean, and other scripts
  reachable through analyzer configuration.
- Tokenization owned by Rust so language behavior is testable in unit tests.
- Index maintenance transactional with content writes, plus a resumable
  backfill.
- Preserve all existing tenant and visibility filters.

**Non-Goals:**

- External search engine (Meilisearch, OpenSearch) or an embedded file index
  (Tantivy).
- Changes to admin identifier lookups (username, email, instance domain).
- Synonyms, pinyin, or simplified/traditional conversion. These can arrive
  later as token filters without changing the storage model.
- Per-tenant or per-language indexes. One index table is filtered by existing
  tenant joins.

## Decisions

### D1. Rust analyzer, Postgres storage and scoring

`crates/search` (`lemmy_search`) normalizes and segments text into tokens.
Postgres stores the tokens in a `search_document` table and performs matching
(`@@`) and scoring (`ts_rank_cd`). Postgres uses the `simple` text search
configuration with an explicit `'simple'::regconfig` cast, so it only
lowercases the prepared tokens and does not apply English stemming or its own
word boundaries.

Alternatives rejected:

- `zhparser` or `pg_jieba` inside Postgres. Requires a custom database image,
  moves language logic out of Rust, and complicates self-hosted deployments.
- Tantivy or another embedded engine. Multi-replica consistency, tenant
  filtering, and S3-backed durability would all become custom work.

### D2. Search index table

Stored as one polymorphic table:

```sql
CREATE TYPE search_object_type AS ENUM
  ('Post', 'Comment', 'Community', 'Person', 'MultiCommunity');

CREATE TABLE search_document (
  object_type       search_object_type NOT NULL,
  object_id         integer NOT NULL,
  language_id       integer,
  title_tokens      text NOT NULL DEFAULT '',
  body_tokens       text NOT NULL DEFAULT '',
  tokenizer_version integer NOT NULL,
  updated_at        timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (object_type, object_id)
);
CREATE INDEX search_document_tsv_idx ON search_document USING gin (
  (setweight(to_tsvector('simple'::regconfig, title_tokens), 'A') ||
   setweight(to_tsvector('simple'::regconfig, body_tokens), 'B'))
);
CREATE INDEX search_document_title_tsv_idx ON search_document USING gin (
  to_tsvector('simple'::regconfig, title_tokens)
);
```

Rationale:

- Expression indexes keep `tsvector` construction and weighting in Postgres
  without adding `tsvector` columns that Diesel does not type natively. The
  expressions are immutable, so Postgres maintains the GIN indexes, and the
  same expressions appear in query filters and ranking.
- The title expression index gives `title_only` matching without touching the
  body tokens.
- A separate table avoids changing the large
  `post` and `comment` tables, which would rewrite and lock them during
  migration and force changes to the Diesel `Post` and `Comment` structs.
- A polymorphic key cannot carry a foreign key, so `AFTER DELETE` triggers on
  the five content tables remove index rows, including rows deleted through
  foreign-key cascades. Hard-delete code paths also clear the row explicitly,
  and the backfill command can reconcile orphans.

Alternative: five per-type index tables. This would allow FK cascades and typed
joins, but duplicates the migration, write hook, and query code for five
near-identical shapes. The generic table keeps those in one place.

### D3. Analyzer crate and tokenizer choice

`crates/search` provides a small pipeline:

- `Normalizer`: compatibility normalization, case folding, and full-width to
  half-width unification.
- `Segmenter`: per-script segmentation. Alphabetic scripts use Unicode word
  boundaries. Scripts without spaces use a dictionary segmenter when available
  and an n-gram fallback otherwise.
- `TokenFilter`: stop words, minimum length, and deduplication.
- `Analyzer` produces `Token { term, position, field }`. A registry selects
  an analyzer by language hint or detected script, with a script-aware default
  for unknown input.

The default backend is `charabia` (`Tokenizer`, `Normalizer`, `Segmenter`),
which detects language and script and covers Chinese through Jieba and Japanese
and Korean through Lindera. Chinese, Japanese, and Korean are all enabled by
default. The Japanese and Korean dictionaries stay behind cargo features so a
minimal build can drop them; when a feature is off, the script-aware n-gram
fallback handles those runs.

Query analysis uses the same analyzer. Dictionary-segmented terms combine with
`&`, so word order does not affect matching. When the n-gram fallback is active,
consecutive n-grams from one run become a phrase with `<->`. Tokens are escaped
before `to_tsquery`; raw input is never concatenated into a `tsquery` string.

Post bodies and comments are markdown. Strip markdown syntax and link targets
before tokenizing so only visible text becomes terms. URL search stays on the
existing `search_url_only` path.

Alternatives: `jieba-rs` alone (Chinese only), `lindera` directly (more
dictionary setup), and a hand-rolled n-gram segmenter (kept only as fallback).

### D4. Write path and index synchronization

Add `SearchDocument::upsert` and `SearchDocument::delete` helpers in
`lemmy_db_schema`, depending on `lemmy_search`. Call `upsert` inside the
existing write transactions of `Post::{create,update,upsert_apub}`,
`Comment::{create,update,upsert_apub}`, and the community, person, and
multi-community create and update methods. Tokenization runs within the
transaction; content sizes are small.

`language_id` is stored as a hint. Query and index analyzers both use script
detection so missing or wrong language metadata (common for federated content)
does not break matching.

Soft deletes and removes leave the index row in place. Existing visibility
filters in the query builders exclude those records. Hard deletes in
`presence.rs` and `Crud::delete` remove the index row in the same transaction.

### D5. Query integration and sort selection

When `search_term` is set, each query builder joins `search_document` on
`object_id` and `object_type`, filters `title_tsv @@ q` for title-only or
`tsv @@ q` otherwise, and leaves all existing joins and filters intact.

Relevance order is `ts_rank_cd(tsv, q)`. To keep cursor comparison stable, the
sort key is a fixed-point rank `(ts_rank_cd(tsv, q) * 1000000)::bigint`. Ties
order by `published_at DESC` then `id DESC`.

Sort options:

- `/search` gains `sort: Option<SearchSortType>` with `Relevance` (default),
  `New`, `Old`, `Top`, `Hot`, and `Active`.
- `PostSortType`, `CommentSortType`, `CommunitySortType`,
  `PersonSortType`, and `MultiCommunitySortType` each gain a `Relevance`
  variant, and the migration adds that value to the two persisted Postgres sort
  enums. List endpoints with `search_term` use their existing `sort` field.
- A search term with no sort selection defaults to relevance. A relevance
  selection without a usable search term falls back to the content type default
  (site or user default for posts and comments).

`SearchType::All` keeps sorting each sub-list independently. The
`to_single_cursor` and `from_single_cursor` packing in
`federation/search.rs` stays unchanged because each slot remains an opaque
cursor string.

### D6. Relevance cursor pagination

Relevance queries select the fixed-point rank as an extra column alongside the
view row and build cursors from the first and last row's `(rank, id)`. A
dedicated cursor type `SearchCursor { rank: i64, id: i32 }` implements
`PaginationCursorConversion` by reading both values directly from `CursorData`
instead of fetching a content row. `CursorKey<SearchCursor>` wrappers provide
the rank and id keys for `i_love_jesus`, which emits the matching ORDER BY and
tuple comparison.

Non-relevance sorts keep the existing `Post` and `Comment` cursor types.

A relevance cursor is only valid with the same search term that produced it.
Reusing one with a different term is not supported, matching the existing
assumption that filters stay constant across pages.

### D7. Backfill and tokenizer versioning

Add a `backfill-search-index` subcommand to `CmdSubcommand` in
`crates/server/src/lib.rs`. It applies migrations, pages through the content
tables in batches, tokenizes each row, and upserts `search_document` rows with
the current `tokenizer_version`. Rows already indexed at the current version
are skipped, so reruns are idempotent. `--force` reindexes everything, which
also handles a tokenizer version bump. Optional object-type filters and batch
size control are command flags.

### D8. Rollout switch

Add a boolean setting, default enabled, that lets an operator fall back to the
existing `ILIKE` path while a backfill runs or if the index is unavailable. An
existing instance starts with it disabled until the backfill completes, then
enables it. The old `fuzzy_search` and trigram indexes stay in place for this
fallback and for admin identifier lookups.

## Risks / Trade-offs

- [Tokenizer mismatch across versions] -> store `tokenizer_version` and
  reindex on change; the fallback switch covers the transition window.
- [Binary size from CJK dictionaries] -> keep Japanese and Korean behind cargo
  features so a minimal build can opt out, and keep the n-gram fallback for
  languages without a dictionary.
- [Polymorphic table has no FK cascade] -> remove index rows in hard-delete
  paths and provide the backfill command to reconcile orphans.
- [Relevance cursor depends on the query] -> document that a cursor is bound to
  its search term; mismatched reuse returns incomplete results, as with other
  filter changes today.
- [Fixed-point rank rounding] -> scale by 1,000,000 and tie-break on
  publication time and id; equal ranks still order deterministically.
- [Extra join on search queries] -> the GIN-selected `search_document` rows are
  small in count compared with content tables, and the join is on the primary
  key. Benchmark on representative data before release.
- [Markdown stripping can miss edge cases] -> visible text still tokenizes;
  the fallback path remains available.

## Migration Plan

1. Ship the migration that creates `search_object_type` and
   `search_document`, and add the analyzer crate and write hooks.
2. Deploy with the full-text switch off so search continues on the old path.
3. Run `lemmy_server backfill-search-index` until it completes.
4. Enable the full-text switch and verify search results and relevance order.
5. Rollback: turn the switch off. Index tables can remain in place; dropping
   them later is a separate migration.

## Verification notes

`EXPLAIN ANALYZE` was run on the temporary test database with 20,000 synthetic
`search_document` rows. The relevance query used the weighted tsvector
expression and `ts_rank_cd` fixed-point expression from the implementation:

- Direct relevance query: bitmap index scan on `idx_search_document_tsv`,
  1,000 matching rows, top-N sort, execution time 14.5 ms.
- Correlated `EXISTS` filter plus ranking subquery (matching the query builder
  shape): hash semi-join from a 20,000-row outer set to the GIN-selected
  `search_document` rows, then primary-key index lookups for the 1,000 matches
  to compute rank; execution time 21.9 ms.

The expression GIN index was used in both plans. Relevance pagination and
visibility filters were verified with database tests in `lemmy_db_schema`,
`lemmy_db_views_post`, `lemmy_db_views_comment`, `lemmy_db_views_community`,
`lemmy_db_views_person`, `lemmy_db_views_person_saved_combined`, and
`lemmy_api_utils`.

