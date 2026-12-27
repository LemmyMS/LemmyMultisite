# Full-text search

Search for posts, comments, communities, persons, and multi-communities uses a
language-aware analyzer in Rust and a PostgreSQL full-text index. The analyzer
normalizes text and segments it into words; PostgreSQL matches and ranks the
token stream with `tsvector` expressions and GIN indexes.

The index lives in the `search_document` table. Each row stores tokenized title
and body text for one object. Create, update, and delete operations keep the
index in sync, including ActivityPub content and Discourse imports.

## Configuration

Full-text search is enabled by default. Set the top-level config value to
`false` to send search queries through the legacy substring path:

```hjson
{
  fulltext_search_enabled: false
}
```

The switch only affects queries. Writes continue to update the index while it
is disabled, so turning it back on does not lose new content.

## Backfill after upgrade

Existing content has no index rows until a backfill runs. The command applies
pending migrations first, then processes each content type in batches:

```sh
lemmy_server backfill-search-index
```

Options:

- `--batch-size <n>`: rows loaded per batch. Default is 500.
- `--object-types <list>`: comma-separated types to process: `post`,
  `comment`, `community`, `person`, `multi_community`. Default is all.
- `--force`: reindex rows even when they already have the current tokenizer
  version.

By default the command skips rows whose stored `tokenizer_version` matches the
current analyzer version, so rerunning it is safe and cheap. Each run prints
the indexed and skipped counts per object type.

When the analyzer version changes, rows with an older version are picked up by
a normal run. Use `--force` to rebuild everything, for example after changing
normalization rules without bumping the version.

## Rollout and rollback

For an existing installation:

1. Deploy the new code with `fulltext_search_enabled: false`.
2. Run `lemmy_server backfill-search-index` until it completes.
3. Set `fulltext_search_enabled: true` and restart the server.

To roll back, set `fulltext_search_enabled: false` and restart. The index table
and its triggers can stay in place; no schema downgrade is needed.

## Language coverage

Chinese, Japanese, Korean, and several other scripts are enabled in the default
build through `charabia` segmenters and dictionaries. Scripts without a compiled
dictionary fall back to an n-gram segmenter. Builds that need a smaller binary
can disable individual `lemmy_search` language features; the fallback then
handles those scripts.
