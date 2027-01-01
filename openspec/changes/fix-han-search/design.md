## Context

Discourse `lib/search.rb` separates Han runs before segmentation. Lemmy passes language hints to indexing but queries lack those hints. The live query for 御坂 still needs verification.

## Goals / Non-Goals

Find names embedded in mixed text across all indexed fields. Preserve word matching outside Han runs and existing visibility rules. General fuzzy matching is outside scope.

## Decisions

Split normalized Han runs into individual characters on both paths regardless of language hints. Use Chinese word segmentation on each Han query run. Keep consecutive single-character tokens together for names. Join characters within each word with `<->` and separate words with AND. Keep field boundaries distinct so a phrase cannot span title and body. Character positions support single-character queries and allow names to match inside longer indexed words.

Bump the tokenizer version and use the existing resumable backfill. Verify the generated query and API response before attributing the original failure to segmentation.

## Risks / Trade-offs

Common characters increase posting-list sizes. Compare query plans and ranking on representative data. Schedule backfill with deployment because old entries may miss matches until refreshed.

Apply aggregate feed filters only to listings without a nonblank search term. Keep private membership, login and tenant checks on both paths.
