use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseStyle {
    Upper,
    Lower,
    Title,
    Sentence,
    Camel,
    Pascal,
    Snake,
    ScreamingSnake,
    Kebab,
}

impl CaseStyle {
    pub const ALL: &'static [Self] = &[
        Self::Upper,
        Self::Lower,
        Self::Title,
        Self::Sentence,
        Self::Camel,
        Self::Pascal,
        Self::Snake,
        Self::ScreamingSnake,
        Self::Kebab,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Upper => "UPPERCASE",
            Self::Lower => "lowercase",
            Self::Title => "Title Case",
            Self::Sentence => "Sentence case",
            Self::Camel => "camelCase",
            Self::Pascal => "PascalCase",
            Self::Snake => "snake_case",
            Self::ScreamingSnake => "SCREAMING_SNAKE",
            Self::Kebab => "kebab-case",
        }
    }
}

fn split_words(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = input.chars().collect();
    for i in 0..chars.len() {
        let c = chars[i];
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let next = chars.get(i + 1).copied();
        let boundary = matches!(prev, Some(p) if p.is_lowercase() && c.is_uppercase())
            || matches!((prev, next), (Some(p), Some(n)) if p.is_uppercase() && c.is_uppercase() && n.is_lowercase());
        if boundary && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        current.push(c);
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
    }
}

pub fn convert_case(input: &str, style: CaseStyle) -> String {
    match style {
        CaseStyle::Upper => input.to_uppercase(),
        CaseStyle::Lower => input.to_lowercase(),
        CaseStyle::Title => input
            .split_whitespace()
            .map(capitalize)
            .collect::<Vec<_>>()
            .join(" "),
        CaseStyle::Sentence => {
            let lower = input.to_lowercase();
            let mut out = String::with_capacity(lower.len());
            let mut cap_next = true;
            for ch in lower.chars() {
                if cap_next && ch.is_alphabetic() {
                    out.extend(ch.to_uppercase());
                    cap_next = false;
                } else {
                    out.push(ch);
                    if matches!(ch, '.' | '!' | '?' | '\n') {
                        cap_next = true;
                    }
                }
            }
            out
        }
        CaseStyle::Camel => {
            let words = split_words(input);
            words
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    if i == 0 {
                        w.to_lowercase()
                    } else {
                        capitalize(w)
                    }
                })
                .collect()
        }
        CaseStyle::Pascal => split_words(input).iter().map(|w| capitalize(w)).collect(),
        CaseStyle::Snake => split_words(input)
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        CaseStyle::ScreamingSnake => split_words(input)
            .iter()
            .map(|w| w.to_uppercase())
            .collect::<Vec<_>>()
            .join("_"),
        CaseStyle::Kebab => split_words(input)
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
    }
}

pub fn deduplicate_lines(input: &str, case_sensitive: bool) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in input.lines() {
        let key = if case_sensitive {
            line.to_string()
        } else {
            line.to_lowercase()
        };
        if seen.insert(key) {
            out.push(line);
        }
    }
    out.join("\n")
}

pub fn sort_lines(input: &str, reverse: bool, case_sensitive: bool) -> String {
    let mut lines: Vec<&str> = input.lines().collect();
    if case_sensitive {
        lines.sort_unstable();
    } else {
        lines.sort_by_key(|l| l.to_lowercase());
    }
    if reverse {
        lines.reverse();
    }
    lines.join("\n")
}

pub fn normalize_whitespace(input: &str, trim_lines: bool, collapse_spaces: bool) -> String {
    input
        .lines()
        .map(|line| {
            let base = if trim_lines { line.trim() } else { line };
            if collapse_spaces {
                base.split_whitespace().collect::<Vec<_>>().join(" ")
            } else {
                base.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
    Cr,
}

pub fn convert_line_endings(input: &str, target: LineEnding) -> String {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    match target {
        LineEnding::Lf => normalized,
        LineEnding::CrLf => normalized.replace('\n', "\r\n"),
        LineEnding::Cr => normalized.replace('\n', "\r"),
    }
}

pub fn escape_string(input: &str) -> String {
    serde_json::to_string(input)
        .map(|s| s[1..s.len() - 1].to_string())
        .unwrap_or_else(|_| input.to_string())
}

pub fn unescape_string(input: &str) -> Result<String, String> {
    let wrapped = format!("\"{input}\"");
    serde_json::from_str(&wrapped).map_err(|e| format!("invalid escape sequence: {e}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextStats {
    pub bytes: usize,
    pub chars: usize,
    pub words: usize,
    pub lines: usize,
    pub non_empty_lines: usize,
    pub unique_lines: usize,
    pub detected_line_ending: &'static str,
}

pub fn text_stats(input: &str) -> TextStats {
    let lines_vec: Vec<&str> = if input.is_empty() {
        Vec::new()
    } else {
        input.lines().collect()
    };
    let unique: HashSet<&str> = lines_vec.iter().copied().collect();
    let has_crlf = input.contains("\r\n");
    let has_lf = input.replace("\r\n", "").contains('\n');
    let has_cr = input.replace("\r\n", "").contains('\r');
    let detected_line_ending = match (has_crlf, has_lf, has_cr) {
        (true, false, false) => "CRLF",
        (false, true, false) => "LF",
        (false, false, true) => "CR",
        (false, false, false) => "None",
        _ => "Mixed",
    };
    TextStats {
        bytes: input.len(),
        chars: input.chars().count(),
        words: input.split_whitespace().count(),
        lines: lines_vec.len(),
        non_empty_lines: lines_vec.iter().filter(|l| !l.trim().is_empty()).count(),
        unique_lines: unique.len(),
        detected_line_ending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_and_line_utilities() {
        assert_eq!(
            convert_case("oxideKit_fastTool", CaseStyle::Snake),
            "oxide_kit_fast_tool"
        );
        assert_eq!(
            convert_case("oxide_kit_fast", CaseStyle::Camel),
            "oxideKitFast"
        );
        assert_eq!(
            convert_case("oxide kit fast", CaseStyle::Kebab),
            "oxide-kit-fast"
        );
        assert_eq!(deduplicate_lines("a\nb\na\nB", false), "a\nb");
        assert_eq!(sort_lines("c\na\nb", false, true), "a\nb\nc");
        assert_eq!(convert_line_endings("a\r\nb\rc", LineEnding::Lf), "a\nb\nc");
        assert_eq!(
            unescape_string(&escape_string("hi\nthere\t\"ok\"")).unwrap(),
            "hi\nthere\t\"ok\""
        );
        let s = text_stats("hello world\r\nsecond line");
        assert_eq!(s.words, 4);
        assert_eq!(s.lines, 2);
        assert_eq!(s.detected_line_ending, "CRLF");
    }
}
