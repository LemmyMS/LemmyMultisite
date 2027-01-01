## Context

Discourse `lib/search.rb` separates Han runs before segmentation. Lemmy passes language hints to indexing but queries lack those hints. The live query for 御坂 still needs verification.

## Goals / Non-Goals

Find names embedded in mixed text across all indexed fields. Preserve word matching outside Han runs and existing visibility rules. General fuzzy matching is outside scope.

## Decisions

Split normalized Han runs into individual characters on both paths regardless of language hints. Join characters within each query run with `<->` and separate runs with AND. Keep field boundaries distinct so a phrase cannot span title and body. Character positions support single-character queries and avoid dictionary-dependent name splits.

Bump the tokenizer version and use the existing resumable backfill. Verify the generated query and API response before attributing the original failure to segmentation.

## Risks / Trade-offs

Common characters increase posting-list sizes. Compare query plans and ranking on representative data. Schedule backfill with deployment because old entries may miss matches until refreshed.
