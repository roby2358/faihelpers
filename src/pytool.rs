//! Pytool: the call syntax models write, and the extraction of fenced pytool blocks
//! from a response.

use std::sync::LazyLock;

use regex::Regex;

/// One parsed tool call: a function name and its string arguments, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub name: String,
    pub args: Vec<String>,
}

impl Call {
    pub fn new(name: &str, args: &[&str]) -> Call {
        Call { name: name.to_string(), args: args.iter().map(|a| a.to_string()).collect() }
    }
}

/// The calls of every block of a response, in order, and one message per block that
/// failed to parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extraction {
    pub calls: Vec<Call>,
    pub parse_errors: Vec<String>,
}

peg::parser! {
    grammar grammar() for str {
        pub rule block() -> Vec<Call>
            = _ calls:(c:call() _ { c })* { calls }

        rule call() -> Call
            = name:name() _ "(" _ args:argument_list()? _ ")" { Call { name, args: args.unwrap_or_default() } }

        rule name() -> String
            = n:$(['a'..='z' | 'A'..='Z' | '_'] ['a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '-']*) { n.to_string() }

        rule argument_list() -> Vec<String>
            = first:string() rest:(_ "," _ s:string() { s })* (_ ",")? {
                let mut args = vec![first];
                args.extend(rest);
                args
            }

        // Raw before plain, and within each, triple before single.
        rule string() -> String
            = raw_triple_double() / raw_triple_single() / raw_double() / raw_single()
            / triple_double() / triple_single() / double() / single()

        rule raw_triple_double() -> String
            = "r\"\"\"" s:$((!"\"\"\"" [_])*) "\"\"\"" { s.to_string() }
        rule raw_triple_single() -> String
            = "r'''" s:$((!"'''" [_])*) "'''" { s.to_string() }
        rule raw_double() -> String
            = "r\"" s:$((!"\"" [_])*) "\"" { s.to_string() }
        rule raw_single() -> String
            = "r'" s:$((!"'" [_])*) "'" { s.to_string() }

        rule triple_double() -> String
            = "\"\"\"" parts:(!"\"\"\"" p:piece() { p })* "\"\"\"" { parts.concat() }
        rule triple_single() -> String
            = "'''" parts:(!"'''" p:piece() { p })* "'''" { parts.concat() }
        rule double() -> String
            = "\"" parts:(!"\"" p:piece() { p })* "\"" { parts.concat() }
        rule single() -> String
            = "'" parts:(!"'" p:piece() { p })* "'" { parts.concat() }

        /// One escape sequence or one ordinary character of a plain string.
        rule piece() -> String
            = escape() / c:[^ '\\'] { c.to_string() }

        rule escape() -> String
            = "\\" c:[_] { unescape(c) }

        rule _() = quiet!{ ([' ' | '\t' | '\n' | '\r'] / comment())* }

        rule comment() = "#" [^ '\n']* ("\n" / ![_])
    }
}

/// The value of a backslash escape; an unrecognized one keeps its backslash.
fn unescape(c: char) -> String {
    let value = match c {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        '0' => '\0',
        'a' => '\x07',
        'b' => '\x08',
        'f' => '\x0c',
        'v' => '\x0b',
        '\\' | '\'' | '"' => c,
        other => return format!("\\{other}"),
    };
    value.to_string()
}

/// Parses one block of calls. The error says where, what was expected and what was found.
pub fn parse_block(source: &str) -> Result<Vec<Call>, String> {
    grammar::block(source).map_err(|e| {
        let found = source[e.location.offset..]
            .chars()
            .next()
            .map_or("end of input".to_string(), |c| format!("{c:?}"));
        format!(
            "line {}, column {}: expected {} but found {}",
            e.location.line, e.location.column, e.expected, found
        )
    })
}

/// A block opens at a pytool fence followed only by whitespace up to a newline, and runs
/// to the next fence or the end of the response.
static BLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)```pytool\s*\n(.*?)(?:```|$)").expect("block pattern"));

/// Parses every pytool block of a response on its own.
pub fn extract(response: &str) -> Extraction {
    let mut extraction = Extraction { calls: Vec::new(), parse_errors: Vec::new() };
    for captures in BLOCK.captures_iter(response) {
        match parse_block(&captures[1]) {
            Ok(calls) => extraction.calls.extend(calls),
            Err(message) => extraction.parse_errors.push(message),
        }
    }
    extraction
}
