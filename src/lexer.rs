//! Ruby lexer.
//!
//! Produces a flat `Vec<Token>` the parser consumes. Newlines are significant in
//! Ruby (they terminate statements) so they surface as `Token::Newline` rather
//! than being skipped; the parser treats a newline and a `;` identically. Line
//! continuation with a trailing `\`, and newlines right after a binary operator
//! or a `,`/`.`, are swallowed here so the parser never sees a spurious
//! terminator mid-expression — matching Ruby's own "expression clearly
//! continues" rule.
//!
//! Heredocs (`<<END`, `<<~SQL`, `<<-EOT`, `<<'RAW'`), regex literals, `?c`
//! character literals, and `%w[]`/`%i[]` word/symbol arrays are all lexed.
//! Double-quoted `#{…}` interpolation IS handled — the interpolating scan is
//! done in the parser from the raw string body this lexer captures.

use std::fmt;

/// A lexical token with its source line (1-based) for diagnostics and whether
/// whitespace immediately preceded it — Ruby needs the space to disambiguate
/// `foo(x)` (call) from `foo (x)` (command arg) and `h[k]` (index) from
/// `puts [x]` (command arg).
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: Tok,
    pub line: u32,
    pub space: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Float(f64),
    /// Raw string body plus whether it was double-quoted (interpolation allowed).
    Str(String, bool),
    /// A regex literal: `/pattern/flags` — (pattern, flags).
    Regex(String, String),
    Symbol(String),
    /// A double-quoted symbol with `#{…}` interpolation: `:"pre_#{name}"`. The
    /// raw body (escapes and `#{…}` intact) is re-scanned by the parser, which
    /// builds an interpolated string and symbolizes it.
    DSymbol(String),
    Ident(String),
    Const(String), // capitalized identifier
    IVar(String),  // @foo
    CVar(String),  // @@foo
    GVar(String),  // $foo
    Keyword(String),
    Op(String),
    Newline,
    Semicolon,
    Eof,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Int(n) => write!(f, "{n}"),
            Tok::Float(x) => write!(f, "{x}"),
            Tok::Str(s, _) => write!(f, "\"{s}\""),
            Tok::Regex(s, fl) => write!(f, "/{s}/{fl}"),
            Tok::Symbol(s) | Tok::DSymbol(s) => write!(f, ":{s}"),
            Tok::Ident(s) | Tok::Const(s) | Tok::Keyword(s) => write!(f, "{s}"),
            Tok::IVar(s) => write!(f, "@{s}"),
            Tok::CVar(s) => write!(f, "@@{s}"),
            Tok::GVar(s) => write!(f, "${s}"),
            Tok::Op(s) => write!(f, "{s}"),
            Tok::Newline => write!(f, "\\n"),
            Tok::Semicolon => write!(f, ";"),
            Tok::Eof => write!(f, "<eof>"),
        }
    }
}

/// Whether byte `c` can start an identifier. MRI's `is_identchar` counts every
/// non-ASCII byte as an identifier character (`café = 1`, `:Ωmega`, `@ñ`), so a
/// UTF-8 lead or continuation byte never ends or rejects a name.
fn ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || !c.is_ascii()
}

/// Whether byte `c` can continue an identifier (see [`ident_start`]).
fn ident_byte(c: u8) -> bool {
    ident_start(c) || c.is_ascii_digit()
}

pub(crate) const KEYWORDS: &[&str] = &[
    "def", "end", "if", "elsif", "else", "unless", "while", "until", "for", "in", "do", "return",
    "break", "next", "yield", "then", "case", "when", "nil", "true", "false", "and", "or", "not",
    "class", "module", "begin", "rescue", "ensure", "self", "super", "retry", "redo", "alias",
    "undef",
];

/// Tokenize `src`. Returns an error string on an unterminated string or an
/// unexpected byte.
/// A heredoc marker seen mid-line whose body is collected once the line ends.
struct Heredoc {
    delim: String,
    /// `<<~` — strip the common leading indentation from the body.
    squiggly: bool,
    /// `<<-` or `<<~` — the terminator line may be indented.
    indent_term: bool,
    /// Whether the body interpolates (`<<END`/`<<"END"`/`<<~`, but not `<<'END'`).
    interp: bool,
    /// Index in the token stream of the placeholder `Str` token to fill in.
    tok_idx: usize,
}

/// Collect a heredoc body starting at byte offset `start` (the first char after
/// the marker line's newline) up to a line equal to `delim`. Returns the raw
/// body, the offset just past the terminator line, and the number of newlines
/// consumed. `indent_term` allows the terminator to have leading whitespace.
fn collect_heredoc_body(
    b: &[u8],
    start: usize,
    delim: &str,
    indent_term: bool,
) -> (String, usize, u32) {
    let mut body = String::new();
    let mut pos = start;
    let mut lines = 0u32;
    while pos < b.len() {
        let line_start = pos;
        while pos < b.len() && b[pos] != b'\n' {
            pos += 1;
        }
        let line = std::str::from_utf8(&b[line_start..pos]).unwrap_or("");
        let trimmed = if indent_term { line.trim_start() } else { line };
        // Consume the newline (if any) that ends this line.
        let had_nl = pos < b.len();
        if had_nl {
            pos += 1;
            lines += 1;
        }
        if trimmed == delim {
            return (body, pos, lines);
        }
        body.push_str(line);
        body.push('\n');
    }
    // Unterminated: treat the rest of the input as the body.
    (body, pos, lines)
}

/// `<<~` squiggly heredoc: strip the least-indented line's leading whitespace
/// from every line.
fn strip_squiggly(body: &str) -> String {
    // Indentation is measured in columns: a space is one, a tab advances to the
    // next multiple of 8 (as MRI's `dedent_string` does).
    let width_of = |l: &str| -> usize {
        let mut col = 0;
        for c in l.chars() {
            match c {
                ' ' => col += 1,
                '\t' => col = (col / 8 + 1) * 8,
                _ => break,
            }
        }
        col
    };
    let indent = body
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(width_of)
        .min()
        .unwrap_or(0);
    let mut out = String::new();
    for line in body.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        // Remove leading whitespace until `indent` columns are gone; a tab that
        // would overshoot is kept whole.
        let mut col = 0;
        let mut cut = 0;
        for c in content.chars() {
            let next = match c {
                ' ' => col + 1,
                '\t' => (col / 8 + 1) * 8,
                _ => break,
            };
            if next > indent {
                break;
            }
            col = next;
            cut += c.len_utf8();
        }
        out.push_str(&content[cut..]);
        if line.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// The bracket closing a `%`-literal opened by `open` (`(`→`)`), or `open`
/// itself for an unpaired delimiter.
fn closing_delim(open: u8) -> u8 {
    match open {
        b'[' => b']',
        b'(' => b')',
        b'{' => b'}',
        b'<' => b'>',
        other => other,
    }
}

/// Whether `c` can delimit a `%`-literal here. MRI allows any punctuation; `=`
/// is left to the `%=` operator.
fn percent_delim(c: u8) -> bool {
    c.is_ascii_punctuation() && c != b'='
}

/// A regexp literal's body as its `source`: an escaped newline joins the lines,
/// and a backslash goes when it only escaped the delimiter `close` (one that is
/// not itself pattern syntax) or a non-ASCII character.
fn regexp_body(body: &str, close: u8) -> String {
    let b = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    while i < b.len() {
        let start = i;
        if b[i] == b'#' && b.get(i + 1) == Some(&b'{') {
            i = interpolation_end(b, i + 2).unwrap_or(b.len());
        } else if b[i] == b'\\' && i + 1 < b.len() {
            let c = b[i + 1];
            i += 1 + utf8_len(c);
            if c == b'\n' {
                continue;
            }
            if !c.is_ascii() || c == close && !b"$*+.?^|)]}>".contains(&c) {
                out.push_str(&body[start + 1..i]);
                continue;
            }
        } else {
            i += utf8_len(b[i]);
        }
        out.push_str(&body[start..i]);
    }
    out
}

/// Newlines in a skipped stretch of source.
fn count_lines(b: &[u8]) -> u32 {
    b.iter().filter(|c| **c == b'\n').count() as u32
}

/// Offset of the delimiter that ends a quoted body starting at `i`, honouring
/// nested bracket delimiters, backslash escapes and — when `interp` — `#{…}`.
fn quoted_end(b: &[u8], mut i: usize, open: u8, interp: bool) -> Option<usize> {
    let close = closing_delim(open);
    let mut depth = 1u32;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'#' if interp && b.get(i + 1) == Some(&b'{') => {
                i = interpolation_end(b, i + 2)?;
                continue;
            }
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            c if c == open => depth += 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// Offset just past the `}` that closes an interpolation whose code starts at
/// `i`. The code is scanned as code: a brace or quote inside a nested string,
/// `%`-literal, regexp, character literal, comment or punctuation global does
/// not count.
pub(crate) fn interpolation_end(b: &[u8], mut i: usize) -> Option<usize> {
    /// What the previous token was, which decides whether `/`, `%` and `?`
    /// start a literal or are operators.
    #[derive(PartialEq)]
    enum Prev {
        Start,
        Name,
        Value,
    }
    let mut prev = Prev::Start;
    let mut depth = 1u32;
    let mut space = false;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied().unwrap_or(0);
        // A literal starts at an expression start, or as a spaced command
        // argument with nothing between the sigil and its body (`foo /re/`).
        let literal_here =
            prev == Prev::Start || (prev == Prev::Name && space && !matches!(next, b' ' | b'='));
        let was_space = std::mem::replace(&mut space, false);
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => {
                space = true;
                i += 1;
                if c == b'\n' {
                    prev = Prev::Start;
                }
                continue;
            }
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'{' => {
                depth += 1;
                prev = Prev::Start;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
                prev = Prev::Value;
            }
            b'"' | b'\'' | b'`' => {
                i = quoted_end(b, i + 1, c, c != b'\'')?;
                prev = Prev::Value;
            }
            b'$' => {
                // `$"`, `$'`, `$/`: the punctuation names the global.
                if !ident_byte(next) {
                    i += 1;
                }
                prev = Prev::Value;
            }
            b'/' if literal_here => {
                i = quoted_end(b, i + 1, b'/', true)?;
                prev = Prev::Value;
            }
            b'%' if literal_here => {
                let typed = matches!(
                    next,
                    b'q' | b'Q' | b'w' | b'W' | b'i' | b'I' | b'r' | b's' | b'x'
                );
                let at = if typed { i + 2 } else { i + 1 };
                match b.get(at) {
                    Some(&open) if open.is_ascii_punctuation() => {
                        let interp = !matches!(next, b'q' | b'w' | b'i' | b's');
                        i = quoted_end(b, at + 1, open, interp)?;
                        prev = Prev::Value;
                    }
                    _ => prev = Prev::Start,
                }
            }
            // `?x` / `?\n` — one character, not followed by more of a name.
            b'?' if prev != Prev::Value && (prev == Prev::Start || was_space) => {
                let len = if next == b'\\' { 2 } else { utf8_len(next) };
                let alone = !b.get(i + 1 + len).is_some_and(|c| ident_byte(*c));
                if alone && !next.is_ascii_whitespace() {
                    i += len;
                    prev = Prev::Value;
                } else {
                    prev = Prev::Start;
                }
            }
            c if ident_byte(c) => {
                let start = i;
                while b.get(i + 1).is_some_and(|c| ident_byte(*c)) {
                    i += 1;
                }
                let word = std::str::from_utf8(&b[start..=i]).unwrap_or("");
                prev = if c.is_ascii_digit()
                    || matches!(word, "self" | "end" | "nil" | "true" | "false")
                {
                    Prev::Value
                } else if KEYWORDS.contains(&word) {
                    Prev::Start
                } else {
                    // `empty?` / `save!` take their suffix with them.
                    if matches!(b.get(i + 1), Some(b'?' | b'!')) && b.get(i + 2) != Some(&b'=') {
                        i += 1;
                    }
                    Prev::Name
                };
            }
            b')' | b']' => prev = Prev::Value,
            _ => prev = Prev::Start,
        }
        i += 1;
    }
    None
}

/// Whether the line after a newline continues the expression before it: the
/// next line (skipping whitespace, blank lines and comments) begins with a
/// `.method` / `&.method` call, or — since Ruby 4.0 — with `&&`, `||`, `and` or
/// `or`. `..`/`...` (a range) does not count.
fn next_line_continues(b: &[u8], mut j: usize) -> bool {
    loop {
        while j < b.len() && matches!(b[j], b' ' | b'\t' | b'\r' | b'\n') {
            j += 1;
        }
        // Skip a comment line.
        if j < b.len() && b[j] == b'#' {
            while j < b.len() && b[j] != b'\n' {
                j += 1;
            }
            continue;
        }
        break;
    }
    let rest = b.get(j..).unwrap_or_default();
    let word = |w: &[u8]| {
        rest.starts_with(w)
            && !rest
                .get(w.len())
                .is_some_and(|c| ident_byte(*c) || *c == b':')
    };
    (rest.first() == Some(&b'.') && rest.get(1) != Some(&b'.'))
        || rest.starts_with(b"&.")
        || rest.starts_with(b"&&")
        || rest.starts_with(b"||")
        || word(b"and")
        || word(b"or")
}

/// Whether the last token names a method rather than operating on what follows:
/// `def ==`, `def self.+`, `x.then`, `alias eql? ==`, `alias a= b=`. A newline
/// after it ends the line.
fn ends_with_method_name(out: &[Token]) -> bool {
    let Some(last) = out.last() else {
        return false;
    };
    let before = |n: usize| out.len().checked_sub(n + 1).map(|k| &out[k]);
    let is_alias = |t: Option<&Token>| {
        t.is_some_and(|t| t.line == last.line && t.kind == Tok::Keyword("alias".into()))
    };
    let named = match before(1).map(|t| &t.kind) {
        Some(Tok::Keyword(k)) => k == "def" || k == "undef",
        Some(Tok::Op(o)) => matches!(o.as_str(), "." | "&." | "::"),
        _ => false,
    };
    let setter = last.kind == Tok::Op("=".into()) && !last.space;
    (named && last.kind != Tok::Op("(".into()))
        || is_alias(before(2))
        || (setter && (is_alias(before(3)) || is_alias(before(4))))
}

/// Whether a trailing `label:` ends its line because it sits in an unbracketed
/// `in a:, b:` pattern or `def m a:, b:` parameter list. Everywhere else a
/// label at the end of a line takes its value from the next one.
fn label_ends_line(out: &[Token]) -> bool {
    let n = out.len();
    let is_label = n >= 2
        && out[n - 1].kind == Tok::Op(":".into())
        && !out[n - 1].space
        && matches!(
            out[n - 2].kind,
            Tok::Ident(_) | Tok::Const(_) | Tok::Keyword(_)
        );
    if !is_label {
        return false;
    }
    let mut depth = 0i32;
    for t in out[..n - 2].iter().rev() {
        match &t.kind {
            Tok::Newline | Tok::Semicolon => return false,
            Tok::Op(o) if matches!(o.as_str(), ")" | "]" | "}") => depth += 1,
            Tok::Op(o) if matches!(o.as_str(), "(" | "[" | "{") => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            Tok::Keyword(k) if depth == 0 && (k == "in" || k == "def") => return true,
            _ => {}
        }
    }
    false
}

/// Whether a `<<` here begins a heredoc rather than a left-shift: true after a
/// value is NOT on the stack (start of expression, after an operator/`(`/`,`),
/// or whenever an unambiguous form (`<<~`/`<<-`/`<<"`/`<<'`) is used.
fn heredoc_here(out: &[Token], after: &[u8], space_before: bool) -> bool {
    // `<<~`/`<<-` open a heredoc only when a delimiter follows (an identifier or
    // a quote); `5<<-1` is a left shift by -1. Whether a value precedes is
    // decided by the position test below, which governs the unambiguous forms
    // too (`x<<~b` is a shift when no space separates it from a value).
    let squiggly = matches!(after.first(), Some(b'~') | Some(b'-'));
    let after_flag = if squiggly { &after[1..] } else { after };
    let quoted = matches!(after_flag.first(), Some(b'"') | Some(b'\'') | Some(b'`'));
    let bare_ok = if squiggly {
        matches!(after_flag.first(), Some(c) if c.is_ascii_alphabetic() || *c == b'_')
    } else {
        // A bare uppercase/`_` delimiter (`<<END`); a lowercase one (`<<eos`)
        // only when a line of the program is that terminator, since `a <<b` is
        // far more often a shift. `<< x` is always a shift.
        match after_flag.first() {
            Some(c) if c.is_ascii_uppercase() || *c == b'_' => true,
            Some(c) if ident_start(*c) => {
                let len = after_flag.iter().take_while(|c| ident_byte(**c)).count();
                let (name, rest) = after_flag.split_at(len);
                rest.split(|c| *c == b'\n').skip(1).any(|l| l == name)
            }
            _ => false,
        }
    };
    if !quoted && !bare_ok {
        return false;
    }
    // Position test. A heredoc sits where a value would: at expression start
    // (nothing before, or after an operator/keyword), or as a command argument
    // (`puts <<"EOF"` — a space before the `<<` and none after). After a value
    // token with NO preceding space, `<<` is the shift/append operator, so
    // `s<<"b"` and `arr<<CONST` are shifts, not heredocs.
    match out.iter().rev().find(|t| t.kind != Tok::Newline) {
        None => true,
        Some(t) => match &t.kind {
            Tok::Op(o) if o != ")" && o != "]" && o != "}" => true,
            // `class <<self` opens a singleton class.
            Tok::Keyword(k) => k != "class",
            _ => space_before,
        },
    }
}

pub fn lex(src: &str) -> Result<Vec<Token>, String> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1u32;
    let mut out: Vec<Token> = Vec::new();
    // Whether whitespace has been seen since the last emitted token.
    let mut sp = true;
    // Heredoc markers seen on the current line, whose bodies are collected when
    // the line's newline is reached.
    let mut pending: Vec<Heredoc> = Vec::new();

    // Whether a newline here continues the previous expression (last real token
    // is a binary op / comma / dot / open bracket / `=`).
    let continues = |out: &[Token]| -> bool {
        if ends_with_method_name(out) || label_ends_line(out) {
            return false;
        }
        let mut iter = out.iter().rev().filter(|t| t.kind != Tok::Newline);
        match iter.next() {
            None => true,
            Some(t) => {
                // A block-introducing keyword (`then`/`in`/`do`/…) continues
                // onto the next line (one that is a method name was ruled out
                // above).
                if matches!(&t.kind, Tok::Keyword(k)
                    if matches!(k.as_str(), "and"|"or"|"not"|"if"|"unless"|"elsif"|"while"|"until"|"when"|"do"|"then"|"else"|"in"))
                {
                    return true;
                }
                // `!` and `~` are prefix-only operators: they never end a line
                // that continues onto the next, but they *can* be a bare method
                // name (`def !`, `def ~`), so a trailing one must keep its newline.
                matches!(&t.kind,
                Tok::Op(o) if o != ")" && o != "]" && o != "}" && o != "!" && o != "~" )
            }
        }
    };

    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\r' => {
                sp = true;
                i += 1;
            }
            b'\\' if i + 1 < b.len() && b[i + 1] == b'\n' => {
                // explicit line continuation
                sp = true;
                line += 1;
                i += 2;
            }
            b'\n' => {
                // A newline is swallowed when the previous line clearly continues
                // (trailing operator) OR the next line starts with one (a
                // leading-dot method chain).
                if !continues(&out) && !next_line_continues(b, i + 1) {
                    out.push(Token {
                        kind: Tok::Newline,
                        line,
                        space: core::mem::take(&mut sp),
                    });
                }
                sp = true;
                line += 1;
                i += 1;
                // Collect the bodies of any heredocs opened on this line, in
                // order, from the lines that follow.
                if !pending.is_empty() {
                    for hd in pending.drain(..) {
                        let (raw, next, lines) =
                            collect_heredoc_body(b, i, &hd.delim, hd.indent_term);
                        let body = if hd.squiggly {
                            strip_squiggly(&raw)
                        } else {
                            raw
                        };
                        out[hd.tok_idx].kind = Tok::Str(body, hd.interp);
                        i = next;
                        line += lines;
                    }
                }
            }
            // `=begin` … `=end` block comment: both markers must sit at the start
            // of a line (column 0). Everything between is skipped (prism/node.rb
            // and many generated gem files open with one).
            b'=' if (i == 0 || b[i - 1] == b'\n') && src[i..].starts_with("=begin") => {
                loop {
                    // Advance to the next line.
                    while i < b.len() && b[i] != b'\n' {
                        i += 1;
                    }
                    if i >= b.len() {
                        break;
                    }
                    i += 1; // consume '\n'
                    line += 1;
                    if src[i..].starts_with("=end") {
                        // Skip the `=end` line entirely.
                        while i < b.len() && b[i] != b'\n' {
                            i += 1;
                        }
                        break;
                    }
                }
                sp = true;
            }
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                sp = true;
            }
            b';' => {
                out.push(Token {
                    kind: Tok::Semicolon,
                    line,
                    space: core::mem::take(&mut sp),
                });
                i += 1;
            }
            b'0'..=b'9' => {
                // Radix-prefixed integer literals: `0b1010` (binary), `0o17` /
                // `017` (octal), `0xff` (hex), `0d99` (decimal). A leading `0`
                // followed by octal digits is octal, matching Ruby.
                if b[i] == b'0' && i + 1 < b.len() {
                    let (radix, skip) = match b[i + 1] {
                        b'b' | b'B' => (2u32, 2),
                        b'o' | b'O' => (8, 2),
                        b'x' | b'X' => (16, 2),
                        b'd' | b'D' => (10, 2),
                        c if c.is_ascii_digit() => (8, 1),
                        _ => (0, 0),
                    };
                    if radix != 0 {
                        let dstart = i + skip;
                        let mut j = dstart;
                        while j < b.len() {
                            let c = b[j] as char;
                            if c == '_' || c.is_digit(radix) {
                                j += 1;
                            } else {
                                break;
                            }
                        }
                        let digits: String = src[dstart..j].chars().filter(|c| *c != '_').collect();
                        let this_sp = core::mem::take(&mut sp);
                        match i64::from_str_radix(&digits, radix) {
                            Ok(n) => out.push(Token {
                                kind: Tok::Int(n),
                                line,
                                space: this_sp,
                            }),
                            // Overflows i64 — emit `"<digits>".to_i(<radix>)` so it
                            // parses as a BigInt at runtime (Ruby Integers auto-
                            // promote past the i64 range; `0x8000000000000000`).
                            Err(_) => {
                                let toks = [
                                    Tok::Str(digits.clone(), false),
                                    Tok::Op(".".into()),
                                    Tok::Ident("to_i".into()),
                                    Tok::Op("(".into()),
                                    Tok::Int(radix as i64),
                                    Tok::Op(")".into()),
                                ];
                                for (k, kind) in toks.into_iter().enumerate() {
                                    out.push(Token {
                                        kind,
                                        line,
                                        space: k == 0 && this_sp,
                                    });
                                }
                            }
                        }
                        i = j;
                        continue;
                    }
                }
                let start = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
                    i += 1;
                }
                let mut is_float = false;
                if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                    is_float = true;
                    i += 1;
                    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
                        i += 1;
                    }
                }
                if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                    is_float = true;
                    i += 1;
                    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                        i += 1;
                    }
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let raw: String = src[start..i].chars().filter(|c| *c != '_').collect();
                // A `r` / `i` / `ri` suffix on a NUMBER (not the start of an
                // identifier). `4r` is `Rational(4)`, `3i` is `Complex(0, 3)`,
                // and `2ri` is both. On a decimal the rational is EXACT — MRI's
                // `0.1r` is `(1/10)`, not the nearest double — so it is built
                // from the digits rather than through an f64.
                let num_suffix = |at: usize| -> Option<(&'static str, usize)> {
                    let two = b.get(at) == Some(&b'r') && b.get(at + 1) == Some(&b'i');
                    let (tag, len): (&'static str, usize) = if two {
                        ("ri", 2)
                    } else if b.get(at) == Some(&b'r') {
                        ("r", 1)
                    } else if b.get(at) == Some(&b'i') {
                        ("i", 1)
                    } else {
                        return None;
                    };
                    if b.get(at + len)
                        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
                    {
                        return None;
                    }
                    Some((tag, len))
                };
                if is_float {
                    // An exponent form takes no suffix (`1e2r` is a SyntaxError
                    // in MRI), so only a plain decimal converts exactly.
                    let plain = !raw.contains(['e', 'E']);
                    if let Some((tag, len)) = num_suffix(i).filter(|_| plain) {
                        {
                            let (int_part, frac) = raw.split_once('.').unwrap_or((&raw, ""));
                            let den = 10i64.pow(frac.len() as u32);
                            let digits = format!("{int_part}{frac}");
                            let num: i64 = digits
                                .parse()
                                .map_err(|_| format!("bad rational literal: {raw}"))?;
                            i += len;
                            let this_sp = core::mem::take(&mut sp);
                            let mut synth = vec![
                                Tok::Ident("Rational".into()),
                                Tok::Op("(".into()),
                                Tok::Int(num),
                                Tok::Op(",".into()),
                                Tok::Int(den),
                                Tok::Op(")".into()),
                            ];
                            if tag != "r" {
                                // `0.5i` is `Complex(0, 0.5)`; `0.5ri` is
                                // `Complex(0, Rational(1, 2))`.
                                if tag == "i" {
                                    synth = vec![Tok::Float(
                                        raw.parse().map_err(|_| format!("bad float: {raw}"))?,
                                    )];
                                }
                                let mut wrapped = vec![
                                    Tok::Ident("Complex".into()),
                                    Tok::Op("(".into()),
                                    Tok::Int(0),
                                    Tok::Op(",".into()),
                                ];
                                wrapped.extend(synth);
                                wrapped.push(Tok::Op(")".into()));
                                synth = wrapped;
                            }
                            for (k, kind) in synth.into_iter().enumerate() {
                                out.push(Token {
                                    kind,
                                    line,
                                    space: if k == 0 { this_sp } else { false },
                                });
                            }
                            continue;
                        }
                    }
                    let x: f64 = raw.parse().map_err(|_| format!("bad float: {raw}"))?;
                    out.push(Token {
                        kind: Tok::Float(x),
                        line,
                        space: core::mem::take(&mut sp),
                    });
                } else {
                    let n_res = raw.parse::<i64>();
                    // A trailing `r`/`i` (not part of an identifier) makes a
                    // Rational (`4r` → `Rational(4)`) or imaginary Complex
                    // (`3i` → `Complex(0, 3)`) literal, desugared into a call.
                    let suffix = num_suffix(i);
                    let this_sp = core::mem::take(&mut sp);
                    let synth: Vec<Tok> = match (suffix.map(|(t, _)| t), n_res) {
                        (Some("r"), Ok(n)) => vec![
                            Tok::Ident("Rational".into()),
                            Tok::Op("(".into()),
                            Tok::Int(n),
                            Tok::Op(")".into()),
                        ],
                        (Some("i"), Ok(n)) => vec![
                            Tok::Ident("Complex".into()),
                            Tok::Op("(".into()),
                            Tok::Int(0),
                            Tok::Op(",".into()),
                            Tok::Int(n),
                            Tok::Op(")".into()),
                        ],
                        // `2ri` — an imaginary part that is itself a Rational.
                        (Some("ri"), Ok(n)) => vec![
                            Tok::Ident("Complex".into()),
                            Tok::Op("(".into()),
                            Tok::Int(0),
                            Tok::Op(",".into()),
                            Tok::Ident("Rational".into()),
                            Tok::Op("(".into()),
                            Tok::Int(n),
                            Tok::Op(")".into()),
                            Tok::Op(")".into()),
                        ],
                        (_, Ok(n)) => vec![Tok::Int(n)],
                        // Overflows i64 — emit `"<digits>".to_i(10)` so it parses
                        // as a BigInt at runtime (large decimal literals).
                        (_, Err(_)) => vec![
                            Tok::Str(raw.clone(), false),
                            Tok::Op(".".into()),
                            Tok::Ident("to_i".into()),
                            Tok::Op("(".into()),
                            Tok::Int(10),
                            Tok::Op(")".into()),
                        ],
                    };
                    if let Some((_, len)) = suffix {
                        i += len;
                    }
                    for (k, kind) in synth.into_iter().enumerate() {
                        out.push(Token {
                            kind,
                            line,
                            space: if k == 0 { this_sp } else { false },
                        });
                    }
                }
            }
            // A backtick is a command string unless it names the `` ` `` method
            // (`def `(c)`, `obj.`(c)`).
            b'"' | b'\'' | b'`' if c != b'`' || !method_name_pos(&out) => {
                let quote = c;
                let dq = quote != b'\'';
                i += 1;
                let mut s = String::new();
                loop {
                    if i >= b.len() {
                        return Err(format!("unterminated string at line {line}"));
                    }
                    let ch = b[i];
                    if ch == quote {
                        i += 1;
                        break;
                    }
                    if ch == b'\\' && i + 1 < b.len() {
                        // Keep escapes raw for double-quoted (the parser's interp
                        // scan decodes them); decode the essentials for single.
                        let n = b[i + 1];
                        // The escaped character is copied whole: it may be a
                        // multi-byte one (`"\é"`).
                        let cl = utf8_len(n);
                        match n {
                            b'\'' if !dq => s.push('\''),
                            b'\\' if !dq => s.push('\\'),
                            _ => {
                                s.push('\\');
                                s.push_str(&src[i + 1..i + 1 + cl]);
                            }
                        }
                        i += 1 + cl;
                        continue;
                    }
                    // Interpolated code is copied verbatim (the parser re-scans
                    // it), so a quote inside it does not end the string.
                    if dq && ch == b'#' && b.get(i + 1) == Some(&b'{') {
                        let end = interpolation_end(b, i + 2)
                            .ok_or_else(|| format!("unterminated string at line {line}"))?;
                        s.push_str(&src[i..end]);
                        line += count_lines(&b[i..end]);
                        i = end;
                        continue;
                    }
                    if ch == b'\n' {
                        line += 1;
                    }
                    // advance one UTF-8 char
                    let clen = utf8_len(ch);
                    s.push_str(&src[i..i + clen]);
                    i += clen;
                }
                if quote == b'`' {
                    push_xstring(&mut out, Tok::Str(s, true), line, core::mem::take(&mut sp));
                    continue;
                }
                out.push(Token {
                    kind: Tok::Str(s, dq),
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            b'@' => {
                i += 1;
                // `@@name` is a class variable; `@name` an instance variable.
                let class_var = i < b.len() && b[i] == b'@';
                if class_var {
                    i += 1;
                }
                let start = i;
                while i < b.len() && ident_byte(b[i]) {
                    i += 1;
                }
                let name = src[start..i].to_string();
                out.push(Token {
                    kind: if class_var {
                        Tok::CVar(name)
                    } else {
                        Tok::IVar(name)
                    },
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            b'$' => {
                i += 1;
                let start = i;
                // Special single-punctuation globals: `$~` (last MatchData),
                // `$&` (whole match), `` $` `` (pre-match), `$'` (post-match),
                // `$+` (last group), `$,` (output field separator), `$\` (output
                // record separator), `$;` (input field separator), `$/` (input
                // record separator), `$!` (last error), `$:` (load path, alias of
                // `$LOAD_PATH`), `$"` (loaded features, alias of
                // `$LOADED_FEATURES`). Otherwise an alphanumeric/underscore name.
                // Option globals `$-w` (warnings), `$-v`, `$-d`, `$-i`, `$-a`,
                // `$-l`, `$-p`, `$-F`, `$-0`, `$-W` — `$-` plus one more char.
                if i + 1 < b.len() && b[i] == b'-' {
                    i += 2;
                } else if i < b.len()
                    && matches!(
                        b[i],
                        // match/output/input-related punctuation globals …
                        b'~' | b'&' | b'`' | b'\'' | b'+' | b',' | b'\\' | b';' | b'/' | b'!'
                            | b':' | b'"'
                        // … plus `$?` (last process status), `$$` (pid), `$*`
                        // (ARGV), `$@` (last backtrace), `$<` (ARGF), `$>` (stdout).
                            | b'?' | b'$' | b'*' | b'@' | b'<' | b'>'
                        // … and `$.` (the last line number read).
                            | b'.'
                    )
                {
                    i += 1;
                } else {
                    while i < b.len() && ident_byte(b[i]) {
                        i += 1;
                    }
                }
                out.push(Token {
                    kind: Tok::GVar(src[start..i].to_string()),
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            // `%q(…)` / `%Q(…)` / `%r{…}flags` / `%s(…)` percent literals. The
            // explicit type letter is unambiguous (never the modulo operator);
            // the delimiter is any following punctuation, with `()`/`{}`/`[]`/
            // `<>` nesting. `%q` is single-quoted (no interpolation), `%Q` is
            // double-quoted, `%r` is a Regexp, `%s` is a Symbol.
            b'%' if i + 2 < b.len()
                && matches!(b[i + 1], b'q' | b'Q' | b'r' | b's' | b'x')
                && percent_delim(b[i + 2])
                && !method_name_pos(&out) =>
            {
                let letter = b[i + 1];
                let open = b[i + 2];
                i += 3;
                let start = i;
                // An unterminated literal takes the rest of the input.
                i = quoted_end(b, start, open, !matches!(letter, b'q' | b's')).unwrap_or(b.len());
                line += count_lines(&b[start..i]);
                let body = src[start..i].to_string();
                i += 1; // consume the closing delimiter
                let kind = match letter {
                    b'q' => Tok::Str(body, false),
                    b'Q' => Tok::Str(body, true),
                    b's' => Tok::Symbol(body),
                    b'x' => {
                        push_xstring(
                            &mut out,
                            Tok::Str(body, true),
                            line,
                            core::mem::take(&mut sp),
                        );
                        continue;
                    }
                    _ => {
                        // `%r{…}` — collect trailing regex flags.
                        let fstart = i;
                        while i < b.len() && matches!(b[i], b'i' | b'm' | b'x' | b'o' | b'u' | b'n')
                        {
                            i += 1;
                        }
                        Tok::Regex(
                            regexp_body(&body, closing_delim(open)),
                            src[fstart..i].to_string(),
                        )
                    }
                };
                out.push(Token {
                    kind,
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            // `%w[…]` / `%i[…]` word/symbol arrays → synthetic `[ … ]` tokens so
            // the parser handles them as ordinary array literals.
            b'%' if i + 2 < b.len()
                && matches!(b[i + 1], b'w' | b'i' | b'W' | b'I')
                && percent_delim(b[i + 2])
                && !method_name_pos(&out) =>
            {
                let symbols = matches!(b[i + 1], b'i' | b'I');
                // The uppercase forms (`%W`/`%I`) interpolate like a
                // double-quoted string; the lowercase ones are literal.
                let interp = matches!(b[i + 1], b'W' | b'I');
                let open = b[i + 2];
                let close = closing_delim(open);
                i += 3;
                let start = i;
                // An unterminated literal takes the rest of the input.
                i = quoted_end(b, start, open, interp).unwrap_or(b.len());
                line += count_lines(&b[start..i]);
                let body = &src[start..i];
                i += 1; // consume the closing delimiter
                let words = percent_words(body, interp, open, close);
                out.push(Token {
                    kind: Tok::Op("[".into()),
                    line,
                    space: core::mem::take(&mut sp),
                });
                for (idx, w) in words.iter().enumerate() {
                    if idx > 0 {
                        out.push(Token {
                            kind: Tok::Op(",".into()),
                            line,
                            space: false,
                        });
                    }
                    let kind = match (symbols, interp) {
                        (true, false) => Tok::Symbol(w.clone()),
                        (true, true) => Tok::DSymbol(w.clone()),
                        (false, i) => Tok::Str(w.clone(), i),
                    };
                    out.push(Token {
                        kind,
                        line,
                        space: false,
                    });
                }
                out.push(Token {
                    kind: Tok::Op("]".into()),
                    line,
                    space: false,
                });
            }
            // Bare `%(…)` / `%{…}` / `%|…|` — a double-quoted string
            // (same as `%Q`). Only in value / command-argument position (see
            // `percent_string_start`), so the binary modulo operator (`a % b`,
            // `10 %(3)`, `v % 3`) is left to the operator arm. Requires the
            // delimiter immediately after `%` (a space means modulo).
            b'%' if i + 1 < b.len()
                && percent_delim(b[i + 1])
                && percent_string_start(&out, sp)
                && !method_name_pos(&out) =>
            {
                let open = b[i + 1];
                i += 2;
                let start = i;
                // An unterminated literal takes the rest of the input.
                i = quoted_end(b, start, open, true).unwrap_or(b.len());
                line += count_lines(&b[start..i]);
                let body = src[start..i].to_string();
                i += 1; // consume the closing delimiter
                out.push(Token {
                    kind: Tok::Str(body, true),
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            // `?c` character literal → a one-char string. Only when `?` is at an
            // expression start (leading space) and directly followed by an escape
            // (`?\n`) or a lone alnum char (not `?ab`, and not the `? :` ternary).
            // A char literal is only possible where a `?` ternary can't be: at an
            // expression start (leading space, or right after a non-value token such
            // as `(`, `,`, an operator, or another `?`). `include?(??)` glues `??`
            // straight after `(`, so a whitespace-only guard would miss it.
            b'?' if (sp || !prev_is_value(&out))
                && i + 1 < b.len()
                && (b[i + 1] == b'\\'
                    || (b[i + 1].is_ascii_alphanumeric()
                        && (i + 2 >= b.len()
                            || !(b[i + 2].is_ascii_alphanumeric() || b[i + 2] == b'_')))
                    // A punctuation char literal (`?/`, `?.`, `?!`): `?` glued to a
                    // printable non-alphanumeric char (a space after `?` stays a
                    // ternary).
                    || (b[i + 1].is_ascii_graphic() && !b[i + 1].is_ascii_alphanumeric())) =>
            {
                i += 1;
                let ch = if b[i] == b'\\' && i + 1 < b.len() {
                    i += 1;
                    let e = b[i];
                    i += 1;
                    match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b's' => ' ',
                        b'0' => '\0',
                        b'e' => '\x1b',
                        other => other as char,
                    }
                } else {
                    let c = b[i] as char;
                    i += 1;
                    c
                };
                out.push(Token {
                    kind: Tok::Str(ch.to_string(), false),
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            // Operator symbols: `:+`, `:<=>`, `:[]`, … only in value position (so
            // `a ? b : c` ternary and `key: v` hash keys are untouched).
            // An operator symbol (`:+`, `:<<`, `:[]`) — recognized when it can't be
            // a ternary colon: either at the start of an expression, or as a
            // spaced command argument (`foo :<<`). Ternary's `:` is followed by a
            // space, so `op_symbol_at` never matches there.
            // `:"name"` / `:'name'` — a quoted symbol literal (`:"\0foo"`, a name
            // with characters an ordinary symbol can't hold). Interpolation is
            // not evaluated; double-quoted escapes cover `\0 \n \t \e \\ \"`.
            b':' if i + 1 < b.len()
                && (b[i + 1] == b'"' || b[i + 1] == b'\'')
                && (!prev_is_value(&out) || sp)
                && !glued_keyword_label(&out, sp) =>
            {
                let quote = b[i + 1];
                i += 2;
                let mut bytes: Vec<u8> = Vec::new();
                let mut has_interp = false;
                while i < b.len() && b[i] != quote {
                    // A `#{ … }` in a double-quoted symbol is interpolation: copy it
                    // verbatim (braces balanced, nested string literals skipped so an
                    // inner quote doesn't end us) for the parser to re-scan.
                    if quote == b'"' && b[i] == b'#' && b.get(i + 1) == Some(&b'{') {
                        has_interp = true;
                        let end = interpolation_end(b, i + 2)
                            .ok_or_else(|| format!("unterminated string at line {line}"))?;
                        bytes.extend_from_slice(&b[i..end]);
                        line += count_lines(&b[i..end]);
                        i = end;
                        continue;
                    }
                    if quote == b'"' && b[i] == b'\\' && i + 1 < b.len() {
                        // With interpolation the parser's scan decodes escapes, so
                        // keep them raw; otherwise decode the essentials here.
                        bytes.push(b'\\');
                        bytes.push(b[i + 1]);
                        i += 2;
                    } else {
                        bytes.push(b[i]);
                        i += 1;
                    }
                }
                i += 1; // closing quote
                let body = String::from_utf8_lossy(&bytes).into_owned();
                // `:"a #$g"` interpolates through the sigil shorthand too, with
                // no `#{` for the loop above to have spotted.
                let has_interp =
                    has_interp || (quote == b'"' && crate::parser::has_sigil_interp(&body));
                let kind = if has_interp {
                    Tok::DSymbol(body)
                } else if quote == b'"' {
                    // No interpolation: decode the double-quote escapes now.
                    match decode_dquote_escapes(&body) {
                        Some(name) => Tok::Symbol(name),
                        None => return Err(format!("invalid symbol at line {line}")),
                    }
                } else {
                    Tok::Symbol(body)
                };
                out.push(Token {
                    kind,
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            b':' if i + 1 < b.len()
                && op_symbol_at(&src[i + 1..]).is_some()
                && (!prev_is_value(&out) || sp)
                && !glued_keyword_label(&out, sp) =>
            {
                let op = op_symbol_at(&src[i + 1..]).unwrap();
                i += 1 + op.len();
                out.push(Token {
                    kind: Tok::Symbol(op.to_string()),
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            b':' if i + 1 < b.len()
                && (ident_start(b[i + 1])
                    || b[i + 1] == b'@'
                    || b[i + 1] == b'$')
                // A `:` glued to the right of a value (`x:true`, `key:String`) is a
                // label colon, not a symbol start — the same disambiguation the
                // operator-symbol case above uses. `foo :bar` (spaced) and
                // expression-start `:bar` still lex as symbols.
                && (!prev_is_value(&out) || sp)
                && !glued_keyword_label(&out, sp) =>
            {
                i += 1;
                let start = i;
                // Instance/class/global-variable symbols keep their sigil:
                // `:@x`, `:@@x`, `:$x`.
                while i < b.len() && b[i] == b'@' {
                    i += 1;
                }
                if i < b.len() && b[i] == b'$' {
                    i += 1;
                }
                while i < b.len() && ident_byte(b[i]) {
                    i += 1;
                }
                // allow trailing ? / ! on symbol/method names, or a single `=` for
                // a setter symbol (`:x=`) — but not `==`/`=~`/`=>` which are ops.
                //
                // `?` and `!` carry the same guard as an ordinary identifier: a
                // following `=` means the operator, not the suffix, so `:b!=:a`
                // is `:b != :a` and not the symbol `:b!` being assigned to.
                if i < b.len()
                    && (((b[i] == b'?' || b[i] == b'!') && b.get(i + 1) != Some(&b'='))
                        || (b[i] == b'='
                            && !matches!(b.get(i + 1), Some(b'=') | Some(b'~') | Some(b'>'))))
                {
                    i += 1;
                }
                out.push(Token {
                    kind: Tok::Symbol(src[start..i].to_string()),
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            // `__END__` alone on a line ends the program; everything after it is
            // the DATA section (out of scope), so lexing stops here. Must sit at
            // column 0 (start of file or right after a newline) and be the whole
            // line (followed by EOF, `\n`, or `\r\n`).
            b'_' if (i == 0 || b[i - 1] == b'\n')
                && src[i..].starts_with("__END__")
                && matches!(b.get(i + 7), None | Some(b'\n') | Some(b'\r')) =>
            {
                break;
            }
            _ if ident_start(c) => {
                let start = i;
                while i < b.len() && ident_byte(b[i]) {
                    i += 1;
                }
                // Method-name suffixes `?` and `!`, with MRI's one condition on
                // them (parse.y `parse_ident`): the suffix is taken only when
                // the NEXT character is not `=`.
                //
                //     if ((c == '!' || c == '?') && !peek(p, '=')) tokadd(p, c);
                //
                // Without that guard `b!=a` reads as the bang-method name `b!`
                // followed by `=`, so the whole comparison silently became an
                // ASSIGNMENT — `p b!=a` printed 1 (the assigned value) instead
                // of true, and `arr.size!=1` raised NoMethodError for a method
                // named `size!=`. Spaces hid it (`b != a` was always right),
                // which is why it survived: only the unspaced form is affected,
                // and that is the form most Ruby is written in.
                if i < b.len() && (b[i] == b'?' || b[i] == b'!') && b.get(i + 1) != Some(&b'=') {
                    i += 1;
                }
                let word = &src[start..i];
                let kind = if KEYWORDS.contains(&word) {
                    Tok::Keyword(word.to_string())
                } else if word.chars().next().is_some_and(char::is_uppercase) {
                    Tok::Const(word.to_string())
                } else {
                    Tok::Ident(word.to_string())
                };
                out.push(Token {
                    kind,
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            // `/pattern/flags` regex literal — when `/` is at an expression start
            // (not a division / `/=`). Body respects `\/` escapes and `[…]`
            // char-classes; trailing `imx` are flags.
            b'/' if regex_start(&out, sp, b.get(i + 1).copied()) => {
                i += 1;
                let mut pat = String::new();
                let mut in_class = false;
                while i < b.len() {
                    let ch = b[i];
                    if ch == b'\\' && i + 1 < b.len() {
                        pat.push('\\');
                        let cl = utf8_len(b[i + 1]);
                        pat.push_str(&src[i + 1..i + 1 + cl]);
                        i += 1 + cl;
                        continue;
                    }
                    // `#{ … }` interpolation — copy the whole expression through
                    // (balanced braces) so a `/`, `[`, etc. inside it does not end
                    // the regex or toggle a char class. The compiler evaluates it.
                    if ch == b'#' && b.get(i + 1) == Some(&b'{') {
                        let end = interpolation_end(b, i + 2)
                            .ok_or_else(|| format!("unterminated regexp at line {line}"))?;
                        pat.push_str(&src[i..end]);
                        line += count_lines(&b[i..end]);
                        i = end;
                        continue;
                    }
                    match ch {
                        b'[' => in_class = true,
                        b']' => in_class = false,
                        b'/' if !in_class => break,
                        b'\n' => line += 1,
                        _ => {}
                    }
                    let cl = utf8_len(ch);
                    pat.push_str(&src[i..i + cl]);
                    i += cl;
                }
                // Consume the closing `/` only if the loop actually reached one
                // (an unterminated regex leaves `i` at end-of-input — never index
                // past it).
                if i < b.len() {
                    i += 1;
                }
                let fstart = i;
                while i < b.len() && matches!(b[i], b'i' | b'm' | b'x' | b'o' | b'u' | b'n') {
                    i += 1;
                }
                let flags = src[fstart..i].to_string();
                out.push(Token {
                    kind: Tok::Regex(regexp_body(&pat, b'/'), flags),
                    line,
                    space: core::mem::take(&mut sp),
                });
            }
            b'<' if i + 2 < b.len() && b[i + 1] == b'<' && heredoc_here(&out, &b[i + 2..], sp) => {
                // A heredoc marker: `<<DELIM`, `<<~DELIM`, `<<-DELIM`, or a quoted
                // delimiter. Consume the marker; the body is filled in when the
                // line's newline is reached.
                let mut j = i + 2;
                let squiggly = b[j] == b'~';
                let dash = b[j] == b'-';
                if squiggly || dash {
                    j += 1;
                }
                let (quote, interp) = match b.get(j) {
                    Some(b'\'') => (Some(b'\''), false),
                    Some(b'"') => (Some(b'"'), true),
                    Some(b'`') => (Some(b'`'), true),
                    _ => (None, true),
                };
                if quote.is_some() {
                    j += 1;
                }
                // A quoted delimiter is everything up to its closing quote
                // (`<<'.,.,'`, `<<~"end;"`); a bare one is an identifier.
                let delim_start = j;
                while j < b.len()
                    && quote.map_or_else(|| ident_byte(b[j]), |q| b[j] != q && b[j] != b'\n')
                {
                    j += 1;
                }
                let delim = src[delim_start..j].to_string();
                if let Some(q) = quote {
                    if b.get(j) == Some(&q) {
                        j += 1;
                    }
                }
                // Emit a placeholder Str token (filled at end of line) and record
                // the pending heredoc. A `` <<`CMD` `` heredoc is a command string.
                if quote == Some(b'`') {
                    push_xstring(
                        &mut out,
                        Tok::Str(String::new(), true),
                        line,
                        core::mem::take(&mut sp),
                    );
                    // `tok_idx` below must name the Str, not the closing `)`.
                    let close = out.pop().expect("push_xstring pushed `)`");
                    pending.push(Heredoc {
                        delim,
                        squiggly,
                        indent_term: squiggly || dash,
                        interp,
                        tok_idx: out.len() - 1,
                    });
                    out.push(close);
                    i = j;
                    continue;
                }
                out.push(Token {
                    kind: Tok::Str(String::new(), interp),
                    line,
                    space: core::mem::take(&mut sp),
                });
                pending.push(Heredoc {
                    delim,
                    squiggly,
                    indent_term: squiggly || dash,
                    interp,
                    tok_idx: out.len() - 1,
                });
                i = j;
            }
            _ => {
                // operators / punctuation, longest match first. Guard the string
                // slices on char boundaries: a multibyte char elsewhere on the
                // line means `i + n` can land inside a codepoint, and slicing a
                // `str` off a boundary panics.
                let three = if i + 3 <= b.len() && src.is_char_boundary(i + 3) {
                    &src[i..i + 3]
                } else {
                    ""
                };
                let two = if i + 2 <= b.len() && src.is_char_boundary(i + 2) {
                    &src[i..i + 2]
                } else {
                    ""
                };
                let op: &str = if matches!(
                    three,
                    "**=" | "<=>" | "===" | "..." | "&&=" | "||=" | "<<=" | ">>="
                ) {
                    three
                } else if matches!(
                    two,
                    "**" | "=="
                        | "!="
                        | "<="
                        | ">="
                        | "&&"
                        | "||"
                        | "+="
                        | "-="
                        | "*="
                        | "/="
                        | "%="
                        | "<<"
                        | ">>"
                        | ".."
                        | "::"
                        | "=>"
                        | "|="
                        | "&="
                        | "^="
                        | "->"
                        | "=~"
                        | "!~"
                        | "&."
                ) {
                    two
                } else {
                    match c {
                        b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&'
                        | b'|' | b'^' | b'~' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b','
                        | b'.' | b':' | b'?' | b'`' => &src[i..i + 1],
                        other => {
                            return Err(format!(
                                "unexpected character '{}' at line {line}",
                                other as char
                            ))
                        }
                    }
                };
                out.push(Token {
                    kind: Tok::Op(op.to_string()),
                    line,
                    space: core::mem::take(&mut sp),
                });
                i += op.len();
            }
        }
    }
    out.push(Token {
        kind: Tok::Eof,
        line,
        space: core::mem::take(&mut sp),
    });
    Ok(out)
}

/// Byte length of the UTF-8 sequence whose lead byte is `b`.
/// Whether a `/` here begins a regex literal rather than division. It does when
/// the previous real token is not a value (so `/` sits at an expression start),
/// or — after a value — when there's a space before `/` but not after (the
/// command-argument form `scan /re/`, versus `a / b` division).
/// True in a method-name position — right after `def`, or after a `.`/`::`/`&.`
/// call dot — where an operator char (`/`, `%`, …) is a method name, not the
/// start of a regex / percent-literal (`def /(o)`, `def %(o)`, `x./(y)`).
/// A command string (`` `cmd` ``, `%x(cmd)`, `` <<`CMD` ``) is a call of the
/// `` ` `` method on self with the interpolated string (parse.y `NODE_XSTR`), so
/// it is lexed as exactly that call, `` `(str) ``, and a user `` def ` ``
/// overrides it as in MRI.
fn push_xstring(out: &mut Vec<Token>, body: Tok, line: u32, space: bool) {
    let tok = |kind, space| Token { kind, line, space };
    out.push(tok(Tok::Ident("`".to_string()), space));
    out.push(tok(Tok::Op("(".to_string()), false));
    out.push(tok(body, false));
    out.push(tok(Tok::Op(")".to_string()), false));
}

fn method_name_pos(out: &[Token]) -> bool {
    match out
        .iter()
        .rev()
        .find(|t| t.kind != Tok::Newline)
        .map(|t| &t.kind)
    {
        Some(Tok::Keyword(k)) if k == "def" => true,
        Some(Tok::Op(o)) => o == "." || o == "::" || o == "&.",
        _ => false,
    }
}

fn regex_start(out: &[Token], sp: bool, next: Option<u8>) -> bool {
    if method_name_pos(out) {
        return false;
    }
    let prev = out.iter().rev().find(|t| t.kind != Tok::Newline);
    let prev_is_value = match prev.map(|t| &t.kind) {
        None => false,
        Some(Tok::Int(_))
        | Some(Tok::Float(_))
        | Some(Tok::Str(_, _))
        | Some(Tok::Regex(_, _))
        | Some(Tok::Ident(_))
        | Some(Tok::Const(_))
        | Some(Tok::IVar(_))
        | Some(Tok::GVar(_))
        | Some(Tok::Symbol(_)) => true,
        Some(Tok::Op(o)) => o == ")" || o == "]" || o == "}",
        Some(Tok::Keyword(k)) => matches!(k.as_str(), "self" | "end" | "true" | "false" | "nil"),
        _ => false,
    };
    if !prev_is_value {
        // A regex position (`=~ /=/`, `(/=/)`): even `/=…` is a regex, not the
        // divide-assign operator.
        return true;
    }
    // After a value, `/=` is the divide-assign operator (`x /= 2`), never a regex.
    if next == Some(b'=') {
        return false;
    }
    // Otherwise a command-argument regex needs a leading space and no space
    // immediately after the `/` (so `foo /re/` is a regex, `a / b` is division).
    sp && !matches!(next, Some(b' ') | Some(b'\t') | None)
}

/// Operator method-name symbols, longest-first so `starts_with` picks the
/// longest (`[]=` before `[]`, `<=>` before `<=` before `<`).
// Longest / most-specific first: `op_symbol_at` takes the first `starts_with`
// match, so `-@`/`+@`/`!~` must precede `-`/`+`/`!` (`:-@` vs `:-`).
const OP_SYMBOLS: &[&str] = &[
    "<=>", "===", "[]=", "**", "==", "!=", "!~", "<=", ">=", "<<", ">>", "=~", "[]", "-@", "+@",
    "+", "-", "*", "/", "%", "<", ">", "&", "|", "^", "~", "!", "`",
];

/// The operator symbol beginning `s` (text right after `:`), or `None`.
fn op_symbol_at(s: &str) -> Option<&'static str> {
    OP_SYMBOLS.iter().find(|op| s.starts_with(**op)).copied()
}

/// Decode a non-interpolating `:"…"` symbol body with the same escapes as a
/// double-quoted string.
fn decode_dquote_escapes(body: &str) -> Option<String> {
    crate::parser::decode_dquote_body(body)
}

/// Whether a `%` here begins a `%(…)`-style double-quoted string rather than
/// the modulo operator. True at an expression start (prev token is not a value),
/// and — like a command-argument regex — after a bare method name (`p %(x)`,
/// `puts %(x)`) with a leading space. After a literal value (number, string,
/// `)`, `]`, ivar/gvar) it stays modulo. MRI additionally treats a bare *local
/// variable* (`foo %(3)` where `foo` is assigned) as modulo via its
/// local-variable table; this lexer has none, so a spaced identifier is always
/// read as a command call (see BUGS.md for the edge cost).
fn percent_string_start(out: &[Token], sp: bool) -> bool {
    // A statement boundary (newline/`;`) immediately before `%` is an expression
    // start, so `%(…)` is a string — `prev_is_value` skips newlines and would
    // otherwise see a `)` from the preceding line's `def foo(x)` and read modulo.
    if matches!(
        out.last().map(|t| &t.kind),
        None | Some(Tok::Newline) | Some(Tok::Semicolon)
    ) {
        return true;
    }
    let prev = out.iter().rev().find(|t| t.kind != Tok::Newline);
    match prev.map(|t| &t.kind) {
        // Bare method name in command position: `p %(x)`.
        Some(Tok::Ident(_)) | Some(Tok::Const(_)) => sp,
        // Otherwise: string at an expression start, modulo after a value.
        _ => !prev_is_value(out),
    }
}

/// Whether the last significant token is a value (so a following `:op` is a
/// ternary colon / hash key, not an operator symbol).
/// A keyword glued directly to a `:` (no preceding space) is a label name, not
/// the start of a symbol: `class:"x"`, `if: 1`, `def f(in: 5)`, `return:5`. MRI
/// lexes every glued `keyword:` as a hash/kwarg label (verified against 4.0.6:
/// `{class:"x"}`→`{class: "x"}`, `{return: 5}`). Distinguishes from `:sym` (the
/// colon precedes the name) and `foo ? a : b` (the ternary colon carries a
/// leading space). A preceding KEYWORD counts as non-value in `prev_is_value`,
/// so without this the symbol branches would swallow `keyword:"…"` / `keyword:x`
/// as a symbol.
fn glued_keyword_label(out: &[Token], sp: bool) -> bool {
    !sp && matches!(out.last().map(|t| &t.kind), Some(Tok::Keyword(_)))
}

fn prev_is_value(out: &[Token]) -> bool {
    let prev = out.iter().rev().find(|t| t.kind != Tok::Newline);
    match prev.map(|t| &t.kind) {
        Some(Tok::Int(_))
        | Some(Tok::Float(_))
        | Some(Tok::Str(_, _))
        | Some(Tok::Regex(_, _))
        | Some(Tok::Ident(_))
        | Some(Tok::Const(_))
        | Some(Tok::IVar(_))
        | Some(Tok::GVar(_))
        | Some(Tok::Symbol(_)) => true,
        Some(Tok::Op(o)) => o == ")" || o == "]" || o == "}",
        Some(Tok::Keyword(k)) => matches!(k.as_str(), "self" | "end" | "true" | "false" | "nil"),
        _ => false,
    }
}

fn utf8_len(b: u8) -> usize {
    match b {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

/// Split a `%w`/`%i` (or, with `interp`, `%W`/`%I`) body into its words, as
/// MRI's QWORDS string scanner does. Unescaped whitespace separates words;
/// `\` before whitespace makes it part of the word. In the literal forms `\\`
/// is one backslash; in every form `\` before a delimiter is that delimiter.
/// Any other `\x` stays as written, which the interpolating forms then run
/// through double-quoted escape processing.
fn percent_words(body: &str, interp: bool, open: u8, close: u8) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        let at = body.len() - chars.as_str().len() - c.len_utf8();
        // Interpolated code is one piece of its word, spaces and all.
        let code = (interp && body[at..].starts_with("#{"))
            .then(|| interpolation_end(body.as_bytes(), at + 2))
            .flatten();
        if let Some(end) = code {
            in_word = true;
            cur.push_str(&body[at..end]);
            chars = body[end..].chars();
        } else if c == '\\' {
            in_word = true;
            match chars.next() {
                Some(n) if n.is_whitespace() => cur.push(n),
                Some(n) if n == open as char || n == close as char || (!interp && n == '\\') => {
                    cur.push(n)
                }
                Some(n) => {
                    cur.push('\\');
                    cur.push(n);
                }
                None => cur.push('\\'),
            }
        } else if c.is_whitespace() {
            if in_word {
                words.push(std::mem::take(&mut cur));
                in_word = false;
            }
        } else {
            in_word = true;
            cur.push(c);
        }
    }
    if in_word {
        words.push(cur);
    }
    words
}
