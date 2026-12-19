use crate::selection::MAX_TEXT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostprocessOptions {
    pub merge_line_breaks: bool,
    pub max_chars: usize,
}

impl Default for PostprocessOptions {
    fn default() -> Self {
        Self {
            merge_line_breaks: false,
            max_chars: MAX_TEXT,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostprocessedText {
    pub text: String,
    pub truncated: bool,
}

pub fn postprocess(raw: &str, options: PostprocessOptions) -> PostprocessedText {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim();
    let processed = if options.merge_line_breaks {
        merge_isolated_line_breaks(trimmed)
    } else {
        trimmed.to_owned()
    };

    let mut chars = processed.chars();
    let truncated_text: String = chars.by_ref().take(options.max_chars).collect();
    let truncated = chars.next().is_some();

    PostprocessedText {
        text: truncated_text,
        truncated,
    }
}

fn merge_isolated_line_breaks(input: &str) -> String {
    let mut paragraphs = Vec::new();
    let mut current_lines: Vec<&str> = Vec::new();

    for line in input.split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !current_lines.is_empty() {
                paragraphs.push(current_lines.join(" "));
                current_lines.clear();
            }
        } else {
            current_lines.push(trimmed);
        }
    }
    if !current_lines.is_empty() {
        paragraphs.push(current_lines.join(" "));
    }

    paragraphs.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_crlf_trims_outer_whitespace_and_preserves_line_breaks_by_default() {
        let out = postprocess(
            "  Bonjour\r\nle monde\r\n\r\nDeuxième paragraphe  \n",
            PostprocessOptions::default(),
        );
        assert_eq!(out.text, "Bonjour\nle monde\n\nDeuxième paragraphe");
        assert!(!out.truncated);
    }

    #[test]
    fn merges_isolated_line_breaks_while_preserving_paragraph_breaks() {
        let out = postprocess(
            "Bonjour\r\nle monde\n\nDeuxième\nparagraphe",
            PostprocessOptions {
                merge_line_breaks: true,
                max_chars: MAX_TEXT,
            },
        );
        assert_eq!(out.text, "Bonjour le monde\n\nDeuxième paragraphe");
        assert!(!out.truncated);
    }

    #[test]
    fn enforces_unicode_character_truncation_limit() {
        let input = "é".repeat(MAX_TEXT + 25);
        let out = postprocess(&input, PostprocessOptions::default());
        assert!(out.truncated);
        assert_eq!(out.text.chars().count(), MAX_TEXT);
    }
}
