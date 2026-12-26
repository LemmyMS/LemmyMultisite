# Tasks

## 1. Analyzer crate

- [ ] 1.1 Create `crates/search` (`lemmy_search`), register it in the workspace,
  and add `charabia`, `unicode-normalization`, and `unicode-segmentation`
  dependencies. Verify with `cargo check -p lemmy_search`.
- [ ] 1.2 Implement the normalizer (compatibility normalization, case folding,
  full-width to half-width) and token types. Verify with unit tests covering
  width and case normalization.
- [ ] 1.3 Implement the charabia-backed analyzer and the script-aware n-gram
  fallback, with a registry keyed by language hint or detected script.
  Japanese and Korean features are enabled by default and can still be
  disabled in a minimal build. Verify with unit tests for Chinese phrases,
  multi-keyword order independence, mixed scripts, and Latin words.
- [ ] 1.4 Implement query analysis that escapes terms and builds a `tsquery`
  string with phrase adjacency inside a segment and `&` across segments. Verify
  with unit tests for special characters and phrase construction.
- [ ] 1.5 Add markdown stripping before post and comment tokenization. Verify
  with a unit test that link labels are indexed and raw markdown and link
  targets are not.

## 2. Index schema and storage helpers

- [ ] 2.1 Add a migration that creates `search_object_type` and
  `search_document` with the generated `tsvector` columns and GIN index.
  Verify by running migrations on a test database and inspecting the table.
- [ ] 2.2 Register the new table and enum in
  `crates/db_schema_file/src/schema.rs` and the enum modules. Verify with
  `cargo check` across the workspace.
- [ ] 2.3 Implement the `SearchDocument` model with `upsert` and `delete`
  helpers that tokenize input and store `tokenizer_version`. Verify with a
  database test that inserts and updates a row and checks stored tokens.

## 3. Write-path synchronization

- [ ] 3.1 Update `Post::{create,update,upsert_apub}` to upsert the index entry
  in the existing transaction. Verify with a database test that creating and
  editing a post updates the index entry.
- [ ] 3.2 Update `Comment::{create,update,upsert_apub}` so local, federated,
  and Discourse-imported comments are indexed. Verify with database tests for
  comment create, edit, and import paths.
- [ ] 3.3 Update community, person, and multi-community create and update paths
  to upsert index entries. Verify with database tests for each type.
- [ ] 3.4 Update hard-delete paths in `presence.rs` and `Crud::delete` to
  remove the matching index entry. Verify with database tests that deleting a
  post or comment removes its index row.
- [ ] 3.5 Add the full-text enable setting to
  `crates/utils/src/settings/structs.rs` with an accessor. Verify with a
  settings parsing test.

## 4. Query integration and relevance

- [ ] 4.1 Add `SearchSortType` and a `Relevance` variant to the post,
  comment, community, person, and multi-community sort enums, keeping JSON and
  TypeScript export working. Verify serialization tests and `cargo check`.
- [ ] 4.2 Extend `PostQuery` to join `search_document` and filter with
  `tsv @@ q` or `title_tsv @@ q`, including the ranking expression. Verify
  with database tests for Chinese terms, multi-word queries, title-only
  filtering, and alt-text matching.
- [ ] 4.3 Extend `CommentQuery`, `CommunityQuery`, `PersonQuery`,
  `MultiCommunityQuery`, and saved post and comment search with the same
  index join and filter. Verify each path with database tests.
- [ ] 4.4 Implement sort selection: relevance as the default when a search term
  is present, explicit overrides, and fallback to the type default when
  relevance is requested without a search term. Verify with query and API tests.
- [ ] 4.5 Add `SearchCursor` plus rank and id `CursorKey` wrappers, select the
  fixed-point rank with relevance queries, and build cursors from the first and
  last rows. Verify pagination tests that walk next and previous pages without
  duplicates or gaps.
- [ ] 4.6 Wire `sort` into the `/search` request and the `Relevance` option
  into list endpoints. Verify API tests for default relevance, explicit `new`,
  explicit `top`, and per-type searches.

## 5. Backfill and rollout

- [ ] 5.1 Add the `backfill-search-index` subcommand with batch size,
  object-type filters, resume, and `--force`. Verify on seeded data that
  existing posts and comments become searchable after a run.
- [ ] 5.2 Implement tokenizer-version skipping so a rerun skips current-version
  rows and `--force` reindexes them. Verify with a test that checks skip and
  force behavior.
- [ ] 5.3 Document the rollout and rollback steps for operators, including the
  backfill command and the enable switch. Verify the documented commands match
  the implemented flags and settings.

## 6. Integration verification

- [ ] 6.1 Verify tenant and visibility behavior with tests: cross-site content,
  banned community, NSFW, blocked users or instances, private instance, and
  soft-deleted content. Verify all cases are excluded as required.
- [ ] 6.2 Run `cargo fmt --check`, `cargo clippy`, and the search-focused test
  suites. Verify they pass.
- [ ] 6.3 Run `EXPLAIN ANALYZE` on a representative relevance query and record
  the plan and timing in the change notes.
