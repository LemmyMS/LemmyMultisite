pub mod analyzer;
pub mod markdown;
pub mod normalize;
pub mod query;

pub use analyzer::AnalyzerRegistry;
use std::sync::LazyLock;

/// Version of the analyzer behavior. Bump this when tokenization changes so the
/// backfill knows which rows need to be reindexed.
pub const TOKENIZER_VERSION: i32 = 2;

static DEFAULT_ANALYZER: LazyLock<AnalyzerRegistry> = LazyLock::new(AnalyzerRegistry::new);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TokenizedDocument {
  pub title_tokens: String,
  pub body_tokens: String,
}

/// Tokenize a single searchable field into a space-separated token string
/// suitable for storage in a Postgres text column.
pub fn tokenize_field(text: &str) -> String {
  let stripped = markdown::strip_markdown(text);
  DEFAULT_ANALYZER.index_field(&stripped)
}

/// Tokenize a document with a weighted title field and body field.
pub fn tokenize_document(title: Option<&str>, body: Option<&str>) -> TokenizedDocument {
  TokenizedDocument {
    title_tokens: title.map(tokenize_field).unwrap_or_default(),
    body_tokens: body.map(tokenize_field).unwrap_or_default(),
  }
}

/// Build a Postgres tsquery string from a user search term, or None when the
/// query contains no searchable tokens.
pub fn build_tsquery(query: &str) -> Option<String> {
  DEFAULT_ANALYZER.build_tsquery(query)
}
