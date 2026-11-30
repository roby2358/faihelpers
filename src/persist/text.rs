//! Text import: a plain text file cut into lines or paragraphs.

use regex::Regex;

use crate::node::Context;

/// How a text file is cut into nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMode {
    Lines,
    Paragraphs,
}

impl TextMode {
    /// The trimmed, non-empty pieces of the text, in order.
    pub(crate) fn pieces(self, text: &str) -> Vec<String> {
        let raw: Vec<String> = match self {
            TextMode::Lines => text.split('\n').map(str::to_string).collect(),
            TextMode::Paragraphs => {
                let blank_lines = Regex::new(r"\n(?:\s*\n)+").expect("valid paragraph pattern");
                blank_lines.split(&text.replace('\r', "")).map(str::to_string).collect()
            }
        };
        raw.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).map(str::to_string).collect()
    }

    /// The context of each imported piece.
    pub(crate) fn context(self) -> Context {
        let context_type = match self {
            TextMode::Lines => "line",
            TextMode::Paragraphs => "paragraph",
        };
        Context::new(context_type, "source", "upload")
    }
}

/// The file name without its last extension.
pub(crate) fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot + 1 < name.len() && !name[dot + 1..].contains('/') => &name[..dot],
        _ => name,
    }
}
