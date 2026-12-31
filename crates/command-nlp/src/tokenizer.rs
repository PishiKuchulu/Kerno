//! Literal-preserving bilingual tokenizer supporting Persian, English, paths,
//! filenames, extensions, drive letters, URLs, quoted strings, and mixed technical terms.

use command_core::{ProtectedLiteral, ProtectedLiteralKind, TextSpan, Token, TokenKind};
use command_i18n::normalize_bilingual_text;

/// Tokenizes `original` using pre-extracted `protected_literals` so paths, filenames,
/// URLs, drive specs, and quoted strings remain atomic tokens with verbatim raw values.
#[must_use]
pub fn tokenize_bilingual(original: &str, protected_literals: &[ProtectedLiteral]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut cursor = 0;

    for lit in protected_literals {
        if lit.span.start_byte > cursor {
            tokenize_non_literal_slice(original, cursor, lit.span.start_byte, &mut tokens);
        }

        let kind = match lit.kind {
            ProtectedLiteralKind::QuotedText => TokenKind::QuotedText,
            ProtectedLiteralKind::FilePath => TokenKind::FilePath,
            ProtectedLiteralKind::Url => TokenKind::Url,
            ProtectedLiteralKind::FileName => TokenKind::FileName,
            ProtectedLiteralKind::DriveSpec => TokenKind::DriveLetter,
        };
        let raw = original[lit.span.start_byte..lit.span.end_byte].to_owned();
        let normalized = match kind {
            TokenKind::DriveLetter => raw
                .chars()
                .next()
                .map(|c| c.to_ascii_uppercase().to_string())
                .unwrap_or_else(|| raw.clone()),
            _ => raw.clone(),
        };
        tokens.push(Token {
            kind,
            raw,
            normalized,
            span: lit.span,
        });
        cursor = lit.span.end_byte;
    }

    if cursor < original.len() {
        tokenize_non_literal_slice(original, cursor, original.len(), &mut tokens);
    }

    tokens
}

fn tokenize_non_literal_slice(original: &str, start: usize, end: usize, out: &mut Vec<Token>) {
    let slice = &original[start..end];
    let mut i = 0;

    while i < slice.len() {
        let rest = &slice[i..];
        let Some(ch) = rest.chars().next() else {
            break;
        };

        if ch.is_whitespace() {
            i += ch.len_utf8();
            continue;
        }

        if is_standalone_punctuation(ch) {
            let tok_start = start + i;
            let tok_end = tok_start + ch.len_utf8();
            let raw = ch.to_string();
            let norm = normalize_bilingual_text(&raw).normalized;
            out.push(Token {
                kind: TokenKind::Punctuation,
                raw,
                normalized: norm,
                span: TextSpan {
                    start_byte: tok_start,
                    end_byte: tok_end,
                },
            });
            i += ch.len_utf8();
            continue;
        }

        let seg_start = i;
        let mut seg_end = i;
        for c in rest.chars() {
            if c.is_whitespace() || is_standalone_punctuation(c) {
                break;
            }
            seg_end += c.len_utf8();
        }

        let raw_slice = &slice[seg_start..seg_end];
        let norm = normalize_bilingual_text(raw_slice).normalized;
        let kind = classify_word_token(&norm);

        out.push(Token {
            kind,
            raw: raw_slice.to_owned(),
            normalized: norm.to_lowercase(),
            span: TextSpan {
                start_byte: start + seg_start,
                end_byte: start + seg_end,
            },
        });

        i = seg_end;
    }
}

fn is_standalone_punctuation(ch: char) -> bool {
    matches!(
        ch,
        ',' | ';' | '?' | '!' | '(' | ')' | '[' | ']' | '،' | '؛' | '؟'
    ) || (ch == '.')
}

fn classify_word_token(norm: &str) -> TokenKind {
    if norm.is_empty() {
        return TokenKind::Punctuation;
    }

    if norm.starts_with('.')
        && norm.len() >= 2
        && norm[1..].chars().all(|c| c.is_ascii_alphanumeric())
    {
        return TokenKind::FileExtension;
    }

    if norm.chars().all(|c| c.is_ascii_digit()) {
        return TokenKind::Number;
    }

    let has_persian = norm.chars().any(|c| {
        matches!(
            c as u32,
            0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
    });
    let has_latin = norm.chars().any(|c| c.is_ascii_alphabetic());

    match (has_persian, has_latin) {
        (true, false) => TokenKind::PersianWord,
        (false, true) => TokenKind::EnglishWord,
        (true, true) => TokenKind::MixedTerm,
        (false, false) => {
            if norm.chars().any(|c| c.is_ascii_digit()) {
                TokenKind::Number
            } else {
                TokenKind::Punctuation
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use command_i18n::extract_protected_literals;

    #[test]
    fn preserves_quoted_filenames_and_paths_as_atomic_tokens() {
        let input = r#"Copy "My Report 2026.pdf" from D:\Work\Reports to ./Archive"#;
        let lits = extract_protected_literals(input);
        let tokens = tokenize_bilingual(input, &lits);

        assert!(
            tokens
                .iter()
                .any(|t| t.kind == TokenKind::QuotedText && t.raw == "\"My Report 2026.pdf\"")
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == TokenKind::FilePath && t.raw == r"D:\Work\Reports")
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == TokenKind::FilePath && t.raw == "./Archive")
        );
    }

    #[test]
    fn tokenizes_mixed_persian_english_with_zwnj_and_drive() {
        let input = "تمام فایل\u{200C}های PDF موجود در درایو D: را پیدا کن.";
        let lits = extract_protected_literals(input);
        let tokens = tokenize_bilingual(input, &lits);

        assert!(
            tokens
                .iter()
                .any(|t| t.kind == TokenKind::PersianWord && t.normalized == "فایل\u{200C}های")
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == TokenKind::EnglishWord && t.normalized == "pdf")
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == TokenKind::DriveLetter && t.normalized == "D")
        );
    }
}
