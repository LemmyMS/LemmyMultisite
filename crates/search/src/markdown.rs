/// Strip markdown syntax so only visible text is tokenized. Link and image
/// targets, autolinks, HTML tags, and code fences are dropped.
pub fn strip_markdown(input: &str) -> String {
  let mut out = String::with_capacity(input.len());
  for line in input.lines() {
    let trimmed = line.trim_start();
    if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
      continue;
    }
    if is_reference_definition(trimmed) {
      continue;
    }
    let mut content = trimmed;
    while let Some(rest) = content.strip_prefix('#') {
      content = rest;
    }
    while let Some(rest) = content.strip_prefix('>') {
      content = rest;
    }
    content = strip_list_marker(content);
    out.push_str(&strip_inline(content));
    out.push('\n');
  }
  out.replace('|', " ")
}

fn is_reference_definition(line: &str) -> bool {
  let Some(rest) = line.strip_prefix('[') else {
    return false;
  };
  let Some((_, after)) = rest.split_once(']') else {
    return false;
  };
  after.starts_with(':')
}

fn strip_list_marker(line: &str) -> &str {
  let trimmed = line.trim_start();
  if let Some(rest) = trimmed
    .strip_prefix("- ")
    .or_else(|| trimmed.strip_prefix("* "))
    .or_else(|| trimmed.strip_prefix("+ "))
  {
    return rest;
  }
  let digits: String = trimmed.chars().take_while(char::is_ascii_digit).collect();
  if !digits.is_empty() {
    let rest = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
    if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
      return rest;
    }
  }
  line
}

fn strip_inline(input: &str) -> String {
  let chars: Vec<char> = input.chars().collect();
  let mut out = String::with_capacity(input.len());
  let mut i = 0;
  while let Some(&c) = chars.get(i) {
    match c {
      '\\' => {
        if let Some(&next) = chars.get(i.saturating_add(1)) {
          out.push(next);
          i = i.saturating_add(2);
        } else {
          i = i.saturating_add(1);
        }
      }
      '!' if chars.get(i.saturating_add(1)) == Some(&'[') => {
        if let Some((label, next)) = parse_bracket_link(&chars, i.saturating_add(1)) {
          out.push_str(&label);
          i = next;
        } else {
          i = i.saturating_add(1);
        }
      }
      '[' => {
        if let Some((label, next)) = parse_bracket_link(&chars, i) {
          out.push_str(&label);
          i = next;
        } else {
          out.push(c);
          i = i.saturating_add(1);
        }
      }
      '<' => {
        if let Some(next) = parse_angle_end(&chars, i) {
          i = next;
        } else {
          out.push(c);
          i = i.saturating_add(1);
        }
      }
      '`' => {
        i = i.saturating_add(1);
      }
      '*' | '_' | '~' => {
        out.push(' ');
        i = i.saturating_add(1);
      }
      _ => {
        out.push(c);
        i = i.saturating_add(1);
      }
    }
  }
  out
}

fn parse_angle_end(chars: &[char], start: usize) -> Option<usize> {
  let mut end = start.saturating_add(1);
  while let Some(&c) = chars.get(end) {
    if c == '>' {
      return Some(end.saturating_add(1));
    }
    if c == '\n' || c == '<' {
      return None;
    }
    end = end.saturating_add(1);
  }
  None
}

fn parse_bracket_link(chars: &[char], start: usize) -> Option<(String, usize)> {
  let close = find_closing_bracket(chars, start)?;
  let label: String = chars
    .iter()
    .skip(start.saturating_add(1))
    .take(close.saturating_sub(start).saturating_sub(1))
    .collect();
  let label = strip_inline(&label);
  let mut next = close.saturating_add(1);
  if chars.get(next) == Some(&'(') {
    if let Some(paren_close) = find_closing_paren(chars, next) {
      next = paren_close.saturating_add(1);
    }
  } else if chars.get(next) == Some(&'[')
    && let Some(bracket_close) = find_closing_bracket(chars, next)
  {
    next = bracket_close.saturating_add(1);
  }
  Some((label, next))
}

fn find_closing_bracket(chars: &[char], start: usize) -> Option<usize> {
  let mut depth = 0usize;
  let mut i = start;
  while let Some(&c) = chars.get(i) {
    match c {
      '[' => depth = depth.saturating_add(1),
      ']' => {
        depth = depth.saturating_sub(1);
        if depth == 0 {
          return Some(i);
        }
      }
      _ => {}
    }
    i = i.saturating_add(1);
  }
  None
}

fn find_closing_paren(chars: &[char], start: usize) -> Option<usize> {
  let mut depth = 0usize;
  let mut i = start;
  while let Some(&c) = chars.get(i) {
    match c {
      '(' => depth = depth.saturating_add(1),
      ')' => {
        depth = depth.saturating_sub(1);
        if depth == 0 {
          return Some(i);
        }
      }
      _ => {}
    }
    i = i.saturating_add(1);
  }
  None
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn keeps_link_label_and_drops_target() {
    let stripped = strip_markdown("See [Lemmy docs](https://example.com/hidden) now");
    assert!(stripped.contains("Lemmy docs"));
    assert!(!stripped.contains("example.com"));
    assert!(!stripped.contains("hidden"));
  }

  #[test]
  fn keeps_image_alt_and_drops_target() {
    let stripped = strip_markdown("![alt text](https://example.com/pic.png)");
    assert!(stripped.contains("alt text"));
    assert!(!stripped.contains("pic.png"));
  }

  #[test]
  fn drops_code_fences_and_emphasis_markers() {
    let stripped = strip_markdown("```rust\nfn main() {}\n```\n**bold** text");
    assert!(stripped.contains("fn main()"));
    assert!(stripped.contains("bold"));
    assert!(!stripped.contains("```"));
    assert!(!stripped.contains('*'));
  }
}
