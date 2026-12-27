use diesel::sql_types::{Array, BigInt, Integer, Text};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use lemmy_db_schema_file::{
  enums::SearchObjectType,
  schema::sql_types::SearchObjectType as SearchObjectTypeSql,
};
use lemmy_utils::{error::LemmyResult, settings::SETTINGS};
use std::collections::HashMap;

/// Build a tsquery for the given search term when full-text search is enabled.
pub fn fulltext_query(search_term: &str) -> Option<String> {
  if !SETTINGS.fulltext_search_enabled {
    return None;
  }
  lemmy_search::build_tsquery(search_term)
}

#[derive(diesel::QueryableByName)]
struct ObjectRank {
  #[diesel(sql_type = Integer)]
  object_id: i32,
  #[diesel(sql_type = BigInt)]
  rank: i64,
}

/// Load fixed-point relevance scores for the given object ids.
pub async fn load_search_ranks(
  conn: &mut AsyncPgConnection,
  object_type: SearchObjectType,
  object_ids: &[i32],
  tsquery: &str,
) -> LemmyResult<HashMap<i32, i64>> {
  if object_ids.is_empty() {
    return Ok(HashMap::new());
  }
  let rows: Vec<ObjectRank> = diesel::sql_query(
    "SELECT object_id, (ts_rank_cd(setweight(to_tsvector('simple'::regconfig, title_tokens), 'A') || setweight(to_tsvector('simple'::regconfig, body_tokens), 'B'), to_tsquery('simple'::regconfig, $2)) * 1000000)::bigint AS rank FROM search_document WHERE object_type = $1 AND object_id = ANY($3)",
  )
  .bind::<SearchObjectTypeSql, _>(object_type)
  .bind::<Text, _>(tsquery)
  .bind::<Array<Integer>, _>(object_ids)
  .get_results(conn)
  .await?;
  Ok(
    rows
      .into_iter()
      .map(|row| (row.object_id, row.rank))
      .collect(),
  )
}

#[macro_export]
macro_rules! search_match_filter {
  ($object_type:expr, $id_column:expr, $tsquery:expr, $title_only:expr) => {{
    let tsquery: String = $tsquery;
    let match_sql = if $title_only {
      "to_tsvector('simple'::regconfig, search_document.title_tokens) @@ to_tsquery('simple'::regconfig, "
    } else {
      "(setweight(to_tsvector('simple'::regconfig, search_document.title_tokens), 'A') || setweight(to_tsvector('simple'::regconfig, search_document.body_tokens), 'B')) @@ to_tsquery('simple'::regconfig, "
    };
    diesel::dsl::sql::<diesel::sql_types::Bool>("EXISTS (SELECT 1 FROM search_document WHERE search_document.object_type = '")
      .sql($object_type)
      .sql("'::search_object_type AND search_document.object_id = ")
      .sql($id_column)
      .sql(" AND ")
      .sql(match_sql)
      .bind::<diesel::sql_types::Text, _>(tsquery)
      .sql("))")
  }};
}

#[macro_export]
macro_rules! search_rank_expr {
  ($object_type:expr, $id_column:expr, $tsquery:expr) => {{
    diesel::dsl::sql::<diesel::sql_types::BigInt>("(SELECT (ts_rank_cd(setweight(to_tsvector('simple'::regconfig, search_document.title_tokens), 'A') || setweight(to_tsvector('simple'::regconfig, search_document.body_tokens), 'B'), to_tsquery('simple'::regconfig, ")
      .bind::<diesel::sql_types::Text, _>($tsquery)
      .sql(")) * 1000000)::bigint FROM search_document WHERE search_document.object_type = '")
      .sql($object_type)
      .sql("'::search_object_type AND search_document.object_id = ")
      .sql($id_column)
      .sql(")")
  }};
}

#[macro_export]
macro_rules! search_cursor_filter {
  ($object_type:expr, $id_column:expr, $tsquery:expr, $op:expr, $rank:expr, $id:expr) => {{
    diesel::dsl::sql::<diesel::sql_types::Bool>("((SELECT (ts_rank_cd(setweight(to_tsvector('simple'::regconfig, search_document.title_tokens), 'A') || setweight(to_tsvector('simple'::regconfig, search_document.body_tokens), 'B'), to_tsquery('simple'::regconfig, ")
      .bind::<diesel::sql_types::Text, _>($tsquery)
      .sql(")) * 1000000)::bigint FROM search_document WHERE search_document.object_type = '")
      .sql($object_type)
      .sql("'::search_object_type AND search_document.object_id = ")
      .sql($id_column)
      .sql("), ")
      .sql($id_column)
      .sql(") ")
      .sql($op)
      .sql(" (")
      .bind::<diesel::sql_types::BigInt, _>($rank)
      .sql(", ")
      .bind::<diesel::sql_types::Integer, _>($id)
      .sql(")")
  }};
}
