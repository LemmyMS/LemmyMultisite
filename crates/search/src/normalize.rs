use unicode_normalization::UnicodeNormalization;

/// Apply compatibility normalization (NFKC) and case folding. NFKC maps
/// full-width forms to half-width forms.
pub fn normalize_text(input: &str) -> String {
  input.nfkc().flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn normalizes_width_and_case() {
    assert_eq!(normalize_text("ＡＢＣ"), "abc");
    assert_eq!(normalize_text("Rust"), "rust");
    assert_eq!(normalize_text("中文"), "中文");
  }
}
