use crate::{
  normalize::normalize_text,
  query::{and_query, phrase_query},
};
use charabia::{TokenKind, Tokenize};

/// Selects a language analyzer based on a language hint or detected script.
#[derive(Debug, Default, Clone, Copy)]
pub struct AnalyzerRegistry;

impl AnalyzerRegistry {
  pub fn new() -> Self {
    Self
  }

  /// Tokenize text for indexing. Repeated tokens are preserved so term
  /// frequency remains visible to ranking.
  pub fn index_tokens(&self, text: &str) -> Vec<String> {
    self.index_tokens_with_hint(text, None)
  }

  /// Tokenize text for indexing, using an optional language hint when the
  /// script detector cannot decide.
  pub fn index_tokens_with_hint(&self, text: &str, language_hint: Option<&str>) -> Vec<String> {
    let normalized = normalize_text(text);
    let mut tokens = Vec::new();
    for run in script_runs(&normalized) {
      if run.starts_with(is_han) {
        tokens.extend(run.chars().map(|c| c.to_string()));
      } else if requires_fallback(run) || hint_requires_fallback(language_hint) {
        tokens.extend(fallback_index_tokens(run));
      } else {
        tokens.extend(charabia_tokens(run));
      }
    }
    tokens
  }

  pub fn index_field(&self, text: &str) -> String {
    self.index_tokens(text).join(" ")
  }

  pub fn index_field_with_hint(&self, text: &str, language_hint: Option<&str>) -> String {
    self.index_tokens_with_hint(text, language_hint).join(" ")
  }

  /// Build a tsquery string from a user search term.
  pub fn build_tsquery(&self, query: &str) -> Option<String> {
    let normalized = normalize_text(query);
    let mut groups = Vec::new();
    for run in script_runs(&normalized) {
      if run.starts_with(is_han) {
        let words = han_words(run);
        for word in words {
          let chars: Vec<_> = word.chars().map(|c| c.to_string()).collect();
          if let Some(phrase) = phrase_query(&chars) {
            groups.push(phrase);
          }
        }
      } else {
        let query = if requires_fallback(run) {
          fallback_query(run)
        } else {
          and_query(&charabia_tokens(run))
        };
        groups.extend(query);
      }
    }
    (!groups.is_empty()).then(|| groups.join(" & "))
  }
}

fn script_runs(mut text: &str) -> impl Iterator<Item = &str> {
  std::iter::from_fn(move || {
    let han = is_han(text.chars().next()?);
    let end = text.find(|c| is_han(c) != han).unwrap_or(text.len());
    let (run, rest) = text.split_at(end);
    text = rest;
    Some(run)
  })
}

fn han_words(run: &str) -> Vec<String> {
  if !cfg!(feature = "chinese") {
    return vec![run.to_owned()];
  }
  let mut words = Vec::new();
  let mut singles = String::new();
  // Use the original span: a lemma may change simplified Han into traditional Han.
  for token in run.tokenize() {
    let word = &run[token.byte_start..token.byte_end];
    if word.chars().count() == 1 {
      singles.push_str(word);
    } else {
      if !singles.is_empty() {
        words.push(std::mem::take(&mut singles));
      }
      words.push(word.to_owned());
    }
  }
  if !singles.is_empty() {
    words.push(singles);
  }
  words
}

fn charabia_tokens(normalized: &str) -> Vec<String> {
  normalized
    .tokenize()
    .filter(|token| matches!(token.kind(), TokenKind::Word | TokenKind::StopWord))
    .map(|token| token.lemma().to_string())
    .filter(|lemma| !lemma.is_empty())
    .collect()
}

fn requires_fallback(text: &str) -> bool {
  text.chars().any(script_disabled)
}

fn hint_requires_fallback(language_hint: Option<&str>) -> bool {
  let Some(hint) = language_hint else {
    return false;
  };
  let hint = hint.to_ascii_lowercase();
  if hint.starts_with("zh") {
    !cfg!(feature = "chinese")
  } else if hint.starts_with("ja") {
    !cfg!(feature = "japanese")
  } else if hint.starts_with("ko") {
    !cfg!(feature = "korean")
  } else if hint.starts_with("th") {
    !cfg!(feature = "thai")
  } else if hint.starts_with("el") {
    !cfg!(feature = "greek")
  } else if hint.starts_with("he") || hint.starts_with("iw") {
    !cfg!(feature = "hebrew")
  } else if hint.starts_with("km") {
    !cfg!(feature = "khmer")
  } else {
    false
  }
}

fn script_disabled(c: char) -> bool {
  if is_han(c) {
    !cfg!(feature = "chinese")
  } else if is_kana(c) {
    !cfg!(feature = "japanese")
  } else if is_hangul(c) {
    !cfg!(feature = "korean")
  } else if is_thai(c) {
    !cfg!(feature = "thai")
  } else if is_greek(c) {
    !cfg!(feature = "greek")
  } else if is_hebrew(c) {
    !cfg!(feature = "hebrew")
  } else if is_khmer(c) {
    !cfg!(feature = "khmer")
  } else {
    false
  }
}

fn is_han(c: char) -> bool {
  matches!(
    u32::from(c),
    0x3400..=0x4DBF
      | 0x4E00..=0x9FFF
      | 0xF900..=0xFAFF
      | 0x20000..=0x2A6DF
      | 0x2A700..=0x2EBEF
      | 0x30000..=0x323AF
  )
}

fn is_kana(c: char) -> bool {
  matches!(
    u32::from(c),
    0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9D
  )
}

fn is_hangul(c: char) -> bool {
  matches!(
    u32::from(c),
    0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF
  )
}

fn is_thai(c: char) -> bool {
  matches!(u32::from(c), 0x0E00..=0x0E7F)
}

fn is_greek(c: char) -> bool {
  matches!(u32::from(c), 0x0370..=0x03FF | 0x1F00..=0x1FFF)
}

fn is_hebrew(c: char) -> bool {
  matches!(u32::from(c), 0x0590..=0x05FF)
}

fn is_khmer(c: char) -> bool {
  matches!(u32::from(c), 0x1780..=0x17FF)
}

fn is_cjk(c: char) -> bool {
  is_han(c) || is_kana(c) || is_hangul(c) || is_thai(c) || is_khmer(c)
}

enum FallbackRun {
  Cjk(String),
  Word(String),
}

fn fallback_runs(text: &str) -> Vec<FallbackRun> {
  let mut runs = Vec::new();
  let mut cjk = String::new();
  let mut word = String::new();
  for c in text.chars() {
    if is_cjk(c) {
      flush_word(&mut word, &mut runs);
      cjk.push(c);
    } else if c.is_alphanumeric() {
      flush_cjk(&mut cjk, &mut runs);
      word.push(c);
    } else {
      flush_cjk(&mut cjk, &mut runs);
      flush_word(&mut word, &mut runs);
    }
  }
  flush_cjk(&mut cjk, &mut runs);
  flush_word(&mut word, &mut runs);
  runs
}

fn flush_cjk(cjk: &mut String, runs: &mut Vec<FallbackRun>) {
  if !cjk.is_empty() {
    runs.push(FallbackRun::Cjk(std::mem::take(cjk)));
  }
}

fn flush_word(word: &mut String, runs: &mut Vec<FallbackRun>) {
  if !word.is_empty() {
    runs.push(FallbackRun::Word(std::mem::take(word)));
  }
}

fn cjk_query_terms(chars: &[char]) -> Vec<String> {
  if chars.len() <= 1 {
    chars.iter().map(char::to_string).collect()
  } else {
    chars
      .windows(2)
      .map(|pair| pair.iter().collect::<String>())
      .collect()
  }
}

fn fallback_index_tokens(text: &str) -> Vec<String> {
  let mut out = Vec::new();
  for run in fallback_runs(text) {
    match run {
      FallbackRun::Word(word) => out.push(word),
      FallbackRun::Cjk(cjk) => {
        let chars: Vec<char> = cjk.chars().collect();
        out.extend(cjk_query_terms(&chars));
      }
    }
  }
  out
}

fn fallback_query(text: &str) -> Option<String> {
  let mut groups = Vec::new();
  for run in fallback_runs(text) {
    match run {
      FallbackRun::Word(word) => {
        if let Some(group) = and_query(&[word]) {
          groups.push(group);
        }
      }
      FallbackRun::Cjk(cjk) => {
        let chars: Vec<char> = cjk.chars().collect();
        if let Some(group) = phrase_query(&cjk_query_terms(&chars)) {
          groups.push(group);
        }
      }
    }
  }
  if groups.is_empty() {
    None
  } else {
    Some(groups.join(" & "))
  }
}

#[cfg(test)]
mod tests {
  #![expect(clippy::unwrap_used)]

  use super::*;

  fn analyzer() -> AnalyzerRegistry {
    AnalyzerRegistry::new()
  }

  #[test]
  fn chinese_phrase_overlaps_query_tokens() {
    let analyzer = analyzer();
    let content = analyzer.index_tokens("支持中文全文搜索");
    let query = analyzer.build_tsquery("中文搜索").unwrap();
    assert_eq!(content.join(" "), "支 持 中 文 全 文 搜 索");
    if cfg!(feature = "chinese") {
      assert_eq!(
        query,
        "('中':AD <-> '文':AD | '中':B <-> '文':B) & ('搜':AD <-> '索':AD | '搜':B <-> '索':B)"
      );
    }
  }

  #[test]
  fn han_names_match_across_script_boundaries() {
    let analyzer = analyzer();
    for hint in [None, Some("zh-Hans"), Some("ja")] {
      let tokens = analyzer.index_tokens_with_hint("御坂0x4e21新人报道", hint);
      assert_eq!(&tokens[..2], ["御", "坂"]);
    }
    assert_eq!(
      analyzer.build_tsquery("御坂").unwrap(),
      "('御':AD <-> '坂':AD | '御':B <-> '坂':B)"
    );
    assert_eq!(analyzer.build_tsquery("御").unwrap(), "'御'");
    assert_eq!(
      analyzer.build_tsquery("替换").unwrap(),
      "('替':AD <-> '换':AD | '替':B <-> '换':B)"
    );
  }

  #[test]
  fn chinese_multi_keyword_ignores_order() {
    let analyzer = analyzer();
    let content = analyzer.index_field("搜索中文");
    let query = analyzer.build_tsquery("中文 搜索").unwrap();
    assert!(query.contains("中") && query.contains("搜"), "{query}");
    assert!(!content.is_empty());
  }

  #[test]
  fn mixed_scripts_and_width() {
    let analyzer = analyzer();
    let content = analyzer.index_field("ＡＢＣ中文");
    assert!(content.contains("abc"), "{content}");
    assert!(content.contains("中 文"), "{content}");
  }

  #[test]
  fn latin_words_are_lowercased() {
    let analyzer = analyzer();
    let content = analyzer.index_field("Rust Fulltext");
    assert_eq!(content, "rust fulltext");
  }

  #[test]
  fn fallback_bigrams_match() {
    let index = fallback_index_tokens("支持中文全文搜索");
    let query = fallback_query("中文搜索").unwrap();
    assert!(index.iter().any(|t| t == "中文"));
    assert!(index.iter().any(|t| t == "搜索"));
    assert!(query.contains("<->"), "{query}");
  }

  #[test]
  fn language_hint_is_accepted() {
    let analyzer = analyzer();
    let tokens = analyzer.index_tokens_with_hint("支持中文全文搜索", Some("zh-Hans"));
    assert!(tokens.iter().any(|t| t == "中"), "{tokens:?}");
  }

  #[test]
  fn empty_query_has_no_tsquery() {
    assert_eq!(analyzer().build_tsquery("   "), None);
  }
}
