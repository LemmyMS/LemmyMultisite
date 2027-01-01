/// Quote a token as a tsquery lexeme, escaping quotes and backslashes.
pub(crate) fn escape_term(term: &str) -> String {
  let mut out = String::with_capacity(term.len() + 2);
  out.push('\'');
  for c in term.chars() {
    match c {
      '\'' => out.push_str("''"),
      '\\' => out.push_str("\\\\"),
      _ => out.push(c),
    }
  }
  out.push('\'');
  out
}

/// Join unique terms with AND.
pub(crate) fn and_query(terms: &[String]) -> Option<String> {
  let mut unique: Vec<&str> = Vec::new();
  for term in terms {
    let term = term.as_str();
    if !term.is_empty() && !unique.contains(&term) {
      unique.push(term);
    }
  }
  if unique.is_empty() {
    None
  } else {
    Some(
      unique
        .iter()
        .map(|term| escape_term(term))
        .collect::<Vec<_>>()
        .join(" & "),
    )
  }
}

/// Join ordered terms as a phrase, preserving adjacency.
pub(crate) fn phrase_query(terms: &[String]) -> Option<String> {
  let terms: Vec<&str> = terms
    .iter()
    .map(String::as_str)
    .filter(|term| !term.is_empty())
    .collect();
  match terms.as_slice() {
    [] => None,
    [term] => Some(escape_term(term)),
    _ => {
      // Keep phrases within one field. Titles have weight A in the combined vector
      // and the default weight D in the title-only GIN index.
      let phrase = |weight: &str| {
        terms
          .iter()
          .map(|term| format!("{}:{weight}", escape_term(term)))
          .collect::<Vec<_>>()
          .join(" <-> ")
      };
      Some(format!("({} | {})", phrase("AD"), phrase("B")))
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn escapes_special_characters() {
    assert_eq!(escape_term("a'b"), "'a''b'");
    assert_eq!(escape_term("a\\b"), "'a\\\\b'");
  }

  #[test]
  fn builds_and_query_without_duplicates() {
    let terms = vec!["rust".to_string(), "search".to_string(), "rust".to_string()];
    assert_eq!(and_query(&terms), Some("'rust' & 'search'".to_string()));
    assert_eq!(and_query(&[]), None);
  }

  #[test]
  fn builds_phrase_query() {
    let terms = vec!["中文".to_string(), "文搜".to_string(), "搜索".to_string()];
    assert_eq!(
      phrase_query(&terms),
      Some(
        "('中文':AD <-> '文搜':AD <-> '搜索':AD | '中文':B <-> '文搜':B <-> '搜索':B)".to_string()
      )
    );
  }
}
