use chrono::{DateTime, Utc};
#[cfg(feature = "full")]
use lemmy_db_schema_file::schema::search_document;
use lemmy_db_schema_file::{enums::SearchObjectType, newtypes::LanguageId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "full", derive(Queryable, Selectable))]
#[cfg_attr(feature = "full", diesel(table_name = search_document))]
#[cfg_attr(feature = "full", diesel(primary_key(object_type, object_id)))]
#[cfg_attr(feature = "full", diesel(check_for_backend(diesel::pg::Pg)))]
pub struct SearchDocument {
  pub object_type: SearchObjectType,
  pub object_id: i32,
  pub language_id: Option<LanguageId>,
  pub title_tokens: String,
  pub body_tokens: String,
  pub tokenizer_version: i32,
  pub updated_at: DateTime<Utc>,
}

#[cfg_attr(feature = "full", derive(Insertable))]
#[cfg_attr(feature = "full", diesel(table_name = search_document))]
pub struct SearchDocumentInsertForm {
  pub object_type: SearchObjectType,
  pub object_id: i32,
  pub language_id: Option<LanguageId>,
  pub title_tokens: String,
  pub body_tokens: String,
  pub tokenizer_version: i32,
  pub updated_at: DateTime<Utc>,
}
