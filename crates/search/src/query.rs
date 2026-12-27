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
  if terms.is_empty() {
    None
  } else {
    Some(
      terms
        .iter()
        .map(|term| escape_term(term))
        .collect::<Vec<_>>()
        .join(" <-> "),
    )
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
      Some("'中文' <-> '文搜' <-> '搜索'".to_string())
    );
  }
}
