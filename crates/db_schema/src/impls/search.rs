use crate::source::{
  comment::Comment,
  community::Community,
  multi_community::MultiCommunity,
  person::Person,
  post::Post,
  search::{SearchDocument, SearchDocumentInsertForm},
};
use chrono::Utc;
use diesel::{ExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper, dsl::insert_into};
use diesel_async::RunQueryDsl;
use lemmy_db_schema_file::{
  enums::SearchObjectType,
  newtypes::LanguageId,
  schema::{comment, community, multi_community, person, post, search_document},
};
use lemmy_diesel_utils::connection::{DbPool, get_conn};
use lemmy_search::{TOKENIZER_VERSION, tokenize_document};
use lemmy_utils::error::{LemmyErrorExt, LemmyErrorType, LemmyResult};
use std::collections::HashMap;

macro_rules! load_backfill_batch {
  ($pool:expr, $table:ident, $model:ident, $variant:ident, $last_id:expr, $batch_size:expr) => {{
    let conn = &mut get_conn($pool).await?;
    $table::table
      .filter($table::id.gt($last_id))
      .order($table::id)
      .limit($batch_size)
      .select($model::as_select())
      .load::<$model>(conn)
      .await?
      .into_iter()
      .map(BackfillEntity::$variant)
      .collect::<Vec<BackfillEntity>>()
  }};
}

impl SearchDocument {
  /// Backfill the search index for one object type. Returns
  /// `(indexed, skipped)` counts.
  pub async fn backfill_object_type(
    pool: &mut DbPool<'_>,
    object_type: SearchObjectType,
    batch_size: i64,
    force: bool,
  ) -> LemmyResult<(usize, usize)> {
    let batch_size = batch_size.max(1);
    let mut last_id = 0;
    let mut indexed = 0usize;
    let mut skipped = 0usize;
    loop {
      let entities = match object_type {
        SearchObjectType::Post => load_backfill_batch!(pool, post, Post, Post, last_id, batch_size),
        SearchObjectType::Comment => {
          load_backfill_batch!(pool, comment, Comment, Comment, last_id, batch_size)
        }
        SearchObjectType::Community => {
          load_backfill_batch!(pool, community, Community, Community, last_id, batch_size)
        }
        SearchObjectType::Person => {
          load_backfill_batch!(pool, person, Person, Person, last_id, batch_size)
        }
        SearchObjectType::MultiCommunity => {
          load_backfill_batch!(
            pool,
            multi_community,
            MultiCommunity,
            MultiCommunity,
            last_id,
            batch_size
          )
        }
      };
      if entities.is_empty() {
        break;
      }
      last_id = entities.last().map(BackfillEntity::id).unwrap_or(last_id);
      let ids: Vec<i32> = entities.iter().map(BackfillEntity::id).collect();
      let existing: HashMap<i32, i32> = {
        let conn = &mut get_conn(pool).await?;
        search_document::table
          .filter(search_document::object_type.eq(object_type))
          .filter(search_document::object_id.eq_any(&ids))
          .select((
            search_document::object_id,
            search_document::tokenizer_version,
          ))
          .load::<(i32, i32)>(conn)
          .await?
          .into_iter()
          .collect()
      };
      for entity in entities {
        let id = entity.id();
        if !force && existing.get(&id) == Some(&TOKENIZER_VERSION) {
          skipped += 1;
          continue;
        }
        match entity {
          BackfillEntity::Post(post) => {
            SearchDocument::sync_post(pool, &post).await?;
          }
          BackfillEntity::Comment(comment) => {
            SearchDocument::sync_comment(pool, &comment).await?;
          }
          BackfillEntity::Community(community) => {
            SearchDocument::sync_community(pool, &community).await?;
          }
          BackfillEntity::Person(person) => {
            SearchDocument::sync_person(pool, &person).await?;
          }
          BackfillEntity::MultiCommunity(multi) => {
            SearchDocument::sync_multi_community(pool, &multi).await?;
          }
        }
        indexed += 1;
      }
    }
    Ok((indexed, skipped))
  }

  /// Tokenize and store the search index entry for a post.
  pub async fn sync_post(pool: &mut DbPool<'_>, post: &Post) -> LemmyResult<Self> {
    let body = join_text(&[
      post.body.as_deref().unwrap_or_default(),
      post.alt_text.as_deref().unwrap_or_default(),
    ]);
    Self::upsert(
      pool,
      SearchObjectType::Post,
      post.id.0,
      Some(post.language_id),
      Some(&post.name),
      Some(&body),
    )
    .await
  }

  /// Tokenize and store the search index entry for a comment.
  pub async fn sync_comment(pool: &mut DbPool<'_>, comment: &Comment) -> LemmyResult<Self> {
    Self::upsert(
      pool,
      SearchObjectType::Comment,
      comment.id.0,
      Some(comment.language_id),
      None,
      Some(&comment.content),
    )
    .await
  }

  /// Tokenize and store the search index entry for a community.
  pub async fn sync_community(pool: &mut DbPool<'_>, community: &Community) -> LemmyResult<Self> {
    let title = join_text(&[
      &community.name,
      community.title.as_deref().unwrap_or_default(),
    ]);
    let body = join_text(&[
      community.summary.as_deref().unwrap_or_default(),
      community.sidebar.as_deref().unwrap_or_default(),
      community.ap_id.inner().as_str(),
    ]);
    Self::upsert(
      pool,
      SearchObjectType::Community,
      community.id.0,
      None,
      Some(&title),
      Some(&body),
    )
    .await
  }

  /// Tokenize and store the search index entry for a person.
  pub async fn sync_person(pool: &mut DbPool<'_>, person: &Person) -> LemmyResult<Self> {
    let title = join_text(&[
      &person.name,
      person.display_name.as_deref().unwrap_or_default(),
    ]);
    let body = join_text(&[
      person.bio.as_deref().unwrap_or_default(),
      person.ap_id.inner().as_str(),
    ]);
    Self::upsert(
      pool,
      SearchObjectType::Person,
      person.id.0,
      None,
      Some(&title),
      Some(&body),
    )
    .await
  }

  /// Tokenize and store the search index entry for a multi-community.
  pub async fn sync_multi_community(
    pool: &mut DbPool<'_>,
    multi: &MultiCommunity,
  ) -> LemmyResult<Self> {
    let title = join_text(&[&multi.name, multi.title.as_deref().unwrap_or_default()]);
    let body = join_text(&[
      multi.summary.as_deref().unwrap_or_default(),
      multi.sidebar.as_deref().unwrap_or_default(),
      multi.ap_id.inner().as_str(),
    ]);
    Self::upsert(
      pool,
      SearchObjectType::MultiCommunity,
      multi.id.0,
      None,
      Some(&title),
      Some(&body),
    )
    .await
  }

  /// Tokenize the given fields and insert or update the search index entry for
  /// an object.
  pub async fn upsert(
    pool: &mut DbPool<'_>,
    object_type: SearchObjectType,
    object_id: i32,
    language_id: Option<LanguageId>,
    title: Option<&str>,
    body: Option<&str>,
  ) -> LemmyResult<Self> {
    let tokens = tokenize_document(title, body);
    let updated_at = Utc::now();
    let form = SearchDocumentInsertForm {
      object_type,
      object_id,
      language_id,
      title_tokens: tokens.title_tokens.clone(),
      body_tokens: tokens.body_tokens.clone(),
      tokenizer_version: TOKENIZER_VERSION,
      updated_at,
    };
    let conn = &mut get_conn(pool).await?;
    insert_into(search_document::table)
      .values(&form)
      .on_conflict((search_document::object_type, search_document::object_id))
      .do_update()
      .set((
        search_document::language_id.eq(language_id),
        search_document::title_tokens.eq(tokens.title_tokens),
        search_document::body_tokens.eq(tokens.body_tokens),
        search_document::tokenizer_version.eq(TOKENIZER_VERSION),
        search_document::updated_at.eq(updated_at),
      ))
      .get_result::<Self>(conn)
      .await
      .with_lemmy_type(LemmyErrorType::CouldntCreate)
  }

  pub async fn read(
    pool: &mut DbPool<'_>,
    object_type: SearchObjectType,
    object_id: i32,
  ) -> LemmyResult<Option<Self>> {
    let conn = &mut get_conn(pool).await?;
    search_document::table
      .filter(search_document::object_type.eq(object_type))
      .filter(search_document::object_id.eq(object_id))
      .select(Self::as_select())
      .first(conn)
      .await
      .optional()
      .with_lemmy_type(LemmyErrorType::NotFound)
  }

  pub async fn delete_for_object(
    pool: &mut DbPool<'_>,
    object_type: SearchObjectType,
    object_id: i32,
  ) -> LemmyResult<usize> {
    let conn = &mut get_conn(pool).await?;
    diesel::delete(
      search_document::table
        .filter(search_document::object_type.eq(object_type))
        .filter(search_document::object_id.eq(object_id)),
    )
    .execute(conn)
    .await
    .with_lemmy_type(LemmyErrorType::Deleted)
  }
}

fn join_text(parts: &[&str]) -> String {
  parts
    .iter()
    .filter(|part| !part.is_empty())
    .copied()
    .collect::<Vec<_>>()
    .join("\n")
}

enum BackfillEntity {
  Post(Post),
  Comment(Comment),
  Community(Community),
  Person(Person),
  MultiCommunity(MultiCommunity),
}

impl BackfillEntity {
  fn id(&self) -> i32 {
    match self {
      BackfillEntity::Post(post) => post.id.0,
      BackfillEntity::Comment(comment) => comment.id.0,
      BackfillEntity::Community(community) => community.id.0,
      BackfillEntity::Person(person) => person.id.0,
      BackfillEntity::MultiCommunity(multi) => multi.id.0,
    }
  }
}

#[cfg(test)]
mod tests {
  #![expect(clippy::expect_used)]

  use super::*;
  use crate::{
    impls::discourse_import::{
      ImportedDiscussionComment,
      ImportedDiscussionTopic,
      create_imported_discussion_comments,
      create_imported_discussion_topics,
      get_or_create_run,
    },
    source::{
      comment::{Comment, CommentInsertForm, CommentUpdateForm},
      community::{Community, CommunityInsertForm, CommunityUpdateForm},
      multi_community::{MultiCommunity, MultiCommunityInsertForm, MultiCommunityUpdateForm},
      person::PersonUpdateForm,
      post::{Post, PostInsertForm, PostUpdateForm},
    },
    test_data::TestData,
  };
  use chrono::Utc;
  use diesel::sql_types::Text;
  use lemmy_diesel_utils::{connection::build_db_pool_for_tests, traits::Crud};
  use pretty_assertions::assert_eq;
  use serial_test::serial;

  #[derive(diesel::QueryableByName)]
  struct MatchCount {
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    count: i64,
  }

  #[tokio::test]
  #[serial]
  async fn upsert_tokenizes_and_updates_index() -> LemmyResult<()> {
    let pool = &build_db_pool_for_tests();
    let pool = &mut pool.into();
    let object_id = 999_999;
    let _ = SearchDocument::delete_for_object(pool, SearchObjectType::Post, object_id).await;

    let first = SearchDocument::upsert(
      pool,
      SearchObjectType::Post,
      object_id,
      None,
      Some("支持中文全文搜索"),
      Some("hello world"),
    )
    .await?;
    assert!(first.title_tokens.contains("中 文"));
    assert!(first.body_tokens.contains("hello"));
    assert_eq!(first.tokenizer_version, TOKENIZER_VERSION);

    let updated = SearchDocument::upsert(
      pool,
      SearchObjectType::Post,
      object_id,
      None,
      Some("new title"),
      Some("替换后的正文"),
    )
    .await?;
    assert!(updated.title_tokens.contains("new"));
    assert!(updated.title_tokens.contains("title"));
    assert!(!updated.title_tokens.contains("中 文"));
    assert_ne!(updated.body_tokens, first.body_tokens);

    let query = lemmy_search::build_tsquery("替换").expect("tsquery");
    let conn = &mut get_conn(pool).await?;
    let matched: MatchCount = diesel::sql_query(
      "SELECT count(*) AS count FROM search_document WHERE object_type = 'Post' \
       AND object_id = $1 AND (setweight(to_tsvector('simple'::regconfig, title_tokens), 'A') \
       || setweight(to_tsvector('simple'::regconfig, body_tokens), 'B')) @@ \
       to_tsquery('simple', $2)",
    )
    .bind::<diesel::sql_types::Integer, _>(object_id)
    .bind::<Text, _>(query)
    .get_result(conn)
    .await?;
    assert_eq!(matched.count, 1);

    let deleted =
      SearchDocument::delete_for_object(pool, SearchObjectType::Post, object_id).await?;
    assert_eq!(deleted, 1);
    assert!(
      SearchDocument::read(pool, SearchObjectType::Post, object_id)
        .await?
        .is_none()
    );
    Ok(())
  }

  #[tokio::test]
  #[serial]
  async fn write_paths_sync_search_document() -> LemmyResult<()> {
    let pool = &build_db_pool_for_tests();
    let pool = &mut pool.into();
    let data = TestData::create(pool).await?;

    // Community create and update
    let community = Community::create(
      pool,
      &CommunityInsertForm::new(
        data.instance.id,
        "search-community".to_string(),
        "pubkey".to_string(),
      ),
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::Community, community.id.0)
      .await?
      .expect("community index row");
    assert!(doc.title_tokens.contains("search"));
    assert!(doc.title_tokens.contains("community"));
    let community = Community::update(
      pool,
      community.id,
      &CommunityUpdateForm {
        summary: Some(Some("community summary text".to_string())),
        ..Default::default()
      },
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::Community, community.id.0)
      .await?
      .expect("community index row after update");
    assert!(doc.body_tokens.contains("summary"));

    // Post create and update
    let post = Post::create(
      pool,
      &PostInsertForm::new("Post title text".to_string(), data.person.id, community.id),
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::Post, post.id.0)
      .await?
      .expect("post index row");
    assert!(doc.title_tokens.contains("title"));
    let post = Post::update(
      pool,
      post.id,
      &PostUpdateForm {
        body: Some(Some("updated body text".to_string())),
        ..Default::default()
      },
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::Post, post.id.0)
      .await?
      .expect("post index row after update");
    assert!(doc.body_tokens.contains("updated"));

    // Comment create and update
    let comment = Comment::create(
      pool,
      &CommentInsertForm::new(
        data.person.id,
        post.id,
        community.id,
        "Initial comment text".to_string(),
      ),
      None,
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::Comment, comment.id.0)
      .await?
      .expect("comment index row");
    assert!(doc.body_tokens.contains("initial"));
    let comment = Comment::update(
      pool,
      comment.id,
      &CommentUpdateForm {
        content: Some("Edited comment text".to_string()),
        ..Default::default()
      },
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::Comment, comment.id.0)
      .await?
      .expect("comment index row after update");
    assert!(doc.body_tokens.contains("edited"));
    assert!(!doc.body_tokens.contains("initial"));

    // Person update
    let person = crate::source::person::Person::update(
      pool,
      data.person.id,
      &PersonUpdateForm {
        display_name: Some(Some("Search Display".to_string())),
        bio: Some(Some("search bio text".to_string())),
        ..Default::default()
      },
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::Person, person.id.0)
      .await?
      .expect("person index row");
    assert!(doc.title_tokens.contains("search"));
    assert!(doc.body_tokens.contains("bio"));

    // Multi-community create and update
    let multi = MultiCommunity::create(
      pool,
      &MultiCommunityInsertForm::new(
        data.person.id,
        data.instance.id,
        "multi-search".to_string(),
        "pubkey".to_string(),
      ),
    )
    .await?;
    let multi = MultiCommunity::update(
      pool,
      multi.id,
      &MultiCommunityUpdateForm {
        title: Some(Some("Multi Title".to_string())),
        summary: Some(Some("multi summary".to_string())),
        sidebar: None,
        deleted: None,
        updated_at: None,
      },
    )
    .await?;
    let doc = SearchDocument::read(pool, SearchObjectType::MultiCommunity, multi.id.0)
      .await?
      .expect("multi-community index row");
    assert!(doc.title_tokens.contains("multi"));
    assert!(doc.body_tokens.contains("summary"));

    // Hard delete removes the index entry
    Post::delete(pool, post.id).await?;
    assert!(
      SearchDocument::read(pool, SearchObjectType::Post, post.id.0)
        .await?
        .is_none()
    );
    Comment::delete(pool, comment.id).await?;
    assert!(
      SearchDocument::read(pool, SearchObjectType::Comment, comment.id.0)
        .await?
        .is_none()
    );
    Ok(())
  }

  #[tokio::test]
  #[serial]
  async fn discourse_import_indexes_content() -> LemmyResult<()> {
    let pool = &build_db_pool_for_tests();
    let pool = &mut pool.into();
    let data = TestData::create(pool).await?;
    let run = get_or_create_run(pool, data.local_site.id, &"a".repeat(64), "v1", 1).await?;
    let community = Community::create(
      pool,
      &CommunityInsertForm::new(
        data.instance.id,
        "import-community".to_string(),
        "pubkey".to_string(),
      ),
    )
    .await?;

    let topics = vec![ImportedDiscussionTopic {
      source_topic_id: format!("topic-{}", run.id),
      source_post_id: format!("post-{}", run.id),
      name: "imported topic title".to_string(),
      creator_id: data.person.id.0,
      community_id: community.id.0,
      body: "imported topic body".to_string(),
      locked: false,
      published_at: Utc::now(),
      updated_at: None,
      deleted: false,
      ap_id: format!("https://import-{}.example/post/1", run.id),
    }];
    let targets =
      create_imported_discussion_topics(pool, run.id, data.local_site.id, &topics).await?;
    let target_id = targets
      .split_first()
      .expect("imported topic target")
      .0
      .target_id;
    let doc = SearchDocument::read(pool, SearchObjectType::Post, target_id)
      .await?
      .expect("imported post index row");
    assert!(doc.title_tokens.contains("imported"));
    assert!(doc.body_tokens.contains("topic"));

    let comments = vec![ImportedDiscussionComment {
      source_id: format!("comment-{}", run.id),
      creator_id: data.person.id.0,
      post_id: target_id,
      community_id: community.id.0,
      content: "imported comment content".to_string(),
      published_at: Utc::now(),
      updated_at: None,
      deleted: false,
      ap_id: format!("https://import-{}.example/comment/1", run.id),
      parent_path: None,
    }];
    let comment_targets =
      create_imported_discussion_comments(pool, run.id, data.local_site.id, &comments).await?;
    let comment_doc = SearchDocument::read(
      pool,
      SearchObjectType::Comment,
      comment_targets
        .split_first()
        .expect("imported comment target")
        .0
        .target_id,
    )
    .await?
    .expect("imported comment index row");
    assert!(comment_doc.body_tokens.contains("imported"));
    Ok(())
  }

  #[tokio::test]
  #[serial]
  async fn backfill_skips_current_and_reindexes_stale_or_forced() -> LemmyResult<()> {
    let pool = &build_db_pool_for_tests();
    let pool = &mut pool.into();
    let data = TestData::create(pool).await?;
    let community = Community::create(
      pool,
      &CommunityInsertForm::new(
        data.instance.id,
        "backfill-community".to_string(),
        "pubkey".to_string(),
      ),
    )
    .await?;
    let post = Post::create(
      pool,
      &PostInsertForm::new(
        "backfill 御坂".to_string(),
        data.person.id,
        community.id,
      ),
    )
    .await?;
    SearchDocument::delete_for_object(pool, SearchObjectType::Post, post.id.0).await?;

    let (indexed, _) =
      SearchDocument::backfill_object_type(pool, SearchObjectType::Post, 10, false).await?;
    assert!(indexed >= 1);
    let doc = SearchDocument::read(pool, SearchObjectType::Post, post.id.0)
      .await?
      .expect("backfilled post");

    {
      let conn = &mut get_conn(pool).await?;
      diesel::sql_query(
        "UPDATE search_document SET tokenizer_version = 1, title_tokens = 'backfill 御坂', updated_at = '2000-01-01' \
         WHERE object_type = 'Post' AND object_id = $1",
      )
      .bind::<diesel::sql_types::Integer, _>(post.id.0)
      .execute(conn)
      .await?;
    }
    SearchDocument::backfill_object_type(pool, SearchObjectType::Post, 10, false).await?;
    let doc_stale = SearchDocument::read(pool, SearchObjectType::Post, post.id.0)
      .await?
      .expect("reindexed post");
    assert_eq!(doc_stale.tokenizer_version, TOKENIZER_VERSION);
    assert_eq!(doc_stale.title_tokens, "backfill 御 坂");
    assert_ne!(doc_stale.updated_at, doc.updated_at);

    {
      let conn = &mut get_conn(pool).await?;
      diesel::sql_query(
        "UPDATE search_document SET updated_at = '2000-01-01' \
         WHERE object_type = 'Post' AND object_id = $1",
      )
      .bind::<diesel::sql_types::Integer, _>(post.id.0)
      .execute(conn)
      .await?;
    }
    let (_, skipped) =
      SearchDocument::backfill_object_type(pool, SearchObjectType::Post, 10, false).await?;
    assert!(skipped >= 1);
    let doc_skipped = SearchDocument::read(pool, SearchObjectType::Post, post.id.0)
      .await?
      .expect("skipped post");
    assert!(doc_skipped.updated_at < doc_stale.updated_at);
    assert_eq!(doc_skipped.tokenizer_version, TOKENIZER_VERSION);

    SearchDocument::backfill_object_type(pool, SearchObjectType::Post, 10, true).await?;
    let doc_forced = SearchDocument::read(pool, SearchObjectType::Post, post.id.0)
      .await?
      .expect("forced post");
    assert_ne!(doc_forced.updated_at, doc_skipped.updated_at);
    Ok(())
  }
}
