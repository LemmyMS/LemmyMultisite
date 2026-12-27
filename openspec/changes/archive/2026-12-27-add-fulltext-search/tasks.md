# Tasks

## 1. Analyzer crate

- [x] 1.1 Create `crates/search` (`lemmy_search`), register it in the workspace,
  and add `charabia`, `unicode-normalization`, and `unicode-segmentation`
  dependencies. Verify with `cargo check -p lemmy_search`.
- [x] 1.2 Implement the normalizer (compatibility normalization, case folding,
  full-width to half-width) and token types. Verify with unit tests covering
  width and case normalization.
- [x] 1.3 Implement the charabia-backed analyzer and the script-aware n-gram
  fallback, with a registry keyed by language hint or detected script.
  Japanese and Korean features are enabled by default and can still be
  disabled in a minimal build. Verify with unit tests for Chinese phrases,
  multi-keyword order independence, mixed scripts, and Latin words.
- [x] 1.4 Implement query analysis that escapes terms and builds a `tsquery`
  string with `&` across terms and phrase adjacency for n-gram fallback runs.
  Verify with unit tests for special characters and phrase construction.
- [x] 1.5 Add markdown stripping before post and comment tokenization. Verify
  with a unit test that link labels are indexed and raw markdown and link
  targets are not.

## 2. Index schema and storage helpers

- [x] 2.1 Add a migration that creates `search_object_type` and
  `search_document` with the generated `tsvector` columns and GIN index.
  Verify by running migrations on a test database and inspecting the table.
- [x] 2.2 Register the new table and enum in
  `crates/db_schema_file/src/schema.rs` and the enum modules. Verify with
  `cargo check` across the workspace.
- [x] 2.3 Implement the `SearchDocument` model with `upsert` and `delete`
  helpers that tokenize input and store `tokenizer_version`. Verify with a
  database test that inserts and updates a row and checks stored tokens.

## 3. Write-path synchronization

- [x] 3.1 Update `Post::{create,update,upsert_apub}` to upsert the index entry
  in the existing transaction. Verify with a database test that creating and
  editing a post updates the index entry.
- [x] 3.2 Update `Comment::{create,update,upsert_apub}` so local, federated,
  and Discourse-imported comments are indexed. Verify with database tests for
  comment create, edit, and import paths.
- [x] 3.3 Update community, person, and multi-community create and update paths
  to upsert index entries. Verify with database tests for each type.
- [x] 3.4 Update hard-delete paths in `presence.rs` and `Crud::delete` to
  remove the matching index entry. Verify with database tests that deleting a
  post or comment removes its index row.
- [x] 3.5 Add the full-text enable setting to
  `crates/utils/src/settings/structs.rs` with an accessor. Verify with a
  settings parsing test.

## 4. Query integration and relevance

- [x] 4.1 Add `SearchSortType` (relevance, new, old, top, hot, active) for
  `/search` and a `Relevance` variant to the post, comment, community,
  person, and multi-community sort enums, updating the persisted Postgres sort
  enum types too. Verify with `cargo check` and the JSON and TypeScript
  derives.
- [x] 4.2 Extend `PostQuery` to filter via the `search_document` index using
  the tsvector expressions, including the ranking expression. Verify with
  database tests for Chinese terms, multi-word queries, title-only filtering,
  and alt-text matching.
- [x] 4.3 Extend `CommentQuery`, `CommunityQuery`, `PersonQuery`,
  `MultiCommunityQuery`, and saved post and comment search with the same
  index filter. Verify each path with database tests.
- [x] 4.4 Implement sort selection: relevance as the default when a search term
  is present, explicit overrides, and fallback to the type default when
  relevance is requested without a search term. Verify with query and API tests.
- [x] 4.5 Add search cursor helpers carrying rank and id, load the fixed-point
  rank for page endpoints, and build cursors from the first and last rows.
  Verify pagination tests that walk next and previous pages without duplicates
  or gaps.
- [x] 4.6 Wire `sort` into the `/search` request and the `Relevance` option
  into list endpoints. Verify API tests for default relevance, explicit `new`,
  explicit `top`, and per-type searches.

## 5. Backfill and rollout

- [x] 5.1 Add the `backfill-search-index` subcommand with batch size,
  object-type filters, resume, and `--force`. Verify on seeded data that
  existing posts and comments become searchable after a run.
- [x] 5.2 Implement tokenizer-version skipping so a rerun skips current-version
  rows and `--force` reindexes them. Verify with a test that checks skip and
  force behavior.
- [x] 5.3 Document the rollout and rollback steps for operators, including the
  backfill command and the enable switch. Verify the documented commands match
  the implemented flags and settings.

## 6. Integration verification

- [x] 6.1 Verify tenant and visibility behavior with tests: cross-site content,
  banned community, NSFW, blocked users or instances, private instance, and
  soft-deleted content. Verify all cases are excluded as required.
- [x] 6.2 Run the search-focused test suites and scoped fmt and clippy checks.
  All search tests pass, and the new and changed core crates pass nightly
  formatting and clippy where the repository itself is clean. The repository
  already has unrelated nightly fmt and workspace clippy failures, so no
  workspace-wide reformat was applied.
- [x] 6.3 Run `EXPLAIN ANALYZE` on a representative relevance query and record
  the plan and timing in the change notes.
