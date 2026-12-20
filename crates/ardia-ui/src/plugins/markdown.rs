pub mod code;
pub mod math;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Marker {
    Bullet,
    Number(String),
    Box(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    pub marker: Marker,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callout {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

pub type Cell = Vec<Span>;

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub align: Vec<Align>,
    pub header: Vec<Cell>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph(Vec<Span>),
    Code {
        text: String,
        language: Option<String>,
        colours: Vec<(usize, code::Kind)>,
    },
    Math(math::Math),
    List(Vec<ListItem>),
    Quote(Vec<Block>),
    Callout(Callout, Vec<Block>),
    Table(Table),
    Footnotes(Vec<(String, Vec<Span>)>),
    Rule,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Style {
    bold: Option<bool>,
    italic: Option<bool>,
    code: Option<bool>,
    strike: Option<bool>,
    url: Option<String>,
}

const ESCAPABLE: &str = "\\`*_[]()#>!+.-$~|{}";
const MAX_DEPTH: usize = 8;
const FURTHEST_CLOSE: usize = 600;
const MAX_INLINE_DEPTH: usize = 16;

pub fn markdown_link(raw: &str) -> Option<String> {
    web_url(raw)
}

fn web_url(raw: &str) -> Option<String> {
    if raw.encode_utf16().count() > 2048
        || raw
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || !authority.is_ascii() {
        return None;
    }
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(host, port)| {
            if !host.starts_with('[') || host.ends_with(']') {
                if port.parse::<u16>().is_ok_and(|p| p > 0) {
                    host
                } else {
                    ""
                }
            } else {
                authority
            }
        });
    if host.is_empty() {
        return None;
    }
    let mut out = String::new();
    for c in raw.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut buffer = [0u8; 4];
            for byte in c.encode_utf8(&mut buffer).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    Some(out)
}

struct Token {
    end: usize,
    text: String,
    extra: Style,
    nested: bool,
    href: Option<String>,
    math: bool,
}

impl Token {
    fn plain(end: usize, text: String) -> Self {
        Token {
            end,
            text,
            extra: Style::default(),
            nested: false,
            href: None,
            math: false,
        }
    }

    fn styled(end: usize, text: &str, extra: Style) -> Self {
        Token {
            extra,
            nested: true,
            ..Token::plain(end, text.to_owned())
        }
    }

    fn link(end: usize, text: &str, href: String) -> Self {
        Token {
            nested: true,
            href: Some(href),
            ..Token::plain(end, text.to_owned())
        }
    }

    fn math(end: usize, text: &str) -> Self {
        Token {
            math: true,
            ..Token::plain(end, text.to_owned())
        }
    }
}

#[derive(Default)]
struct Forward {
    asked: Option<usize>,
    found: Option<usize>,
}

impl Forward {
    fn search(&mut self, from: usize, find: impl Fn(usize) -> Option<usize>) -> Option<usize> {
        if let Some(asked) = self.asked
            && from >= asked
            && self.found.is_none_or(|found| found >= from)
        {
            return self.found;
        }
        self.asked = Some(from);
        self.found = find(from);
        self.found
    }
}

struct Scanner<'a> {
    source: &'a str,
    bytes: &'a [u8],
    tick: Forward,
    bracket: Forward,
    quote: Forward,
    star: Forward,
    strong_star: Forward,
    strong_under: Forward,
    line_end: Forward,
    tail: Option<(usize, Option<(usize, String)>)>,
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str) -> Self {
        Scanner {
            source,
            bytes: source.as_bytes(),
            tick: Forward::default(),
            bracket: Forward::default(),
            quote: Forward::default(),
            star: Forward::default(),
            strong_star: Forward::default(),
            strong_under: Forward::default(),
            line_end: Forward::default(),
            tail: None,
        }
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.bytes.get(at).copied()
    }

    fn char_after(source: &str, mark: u8, from: usize) -> Option<usize> {
        source
            .as_bytes()
            .get(from..)?
            .iter()
            .position(|b| *b == mark)
            .map(|p| p + from)
    }

    fn doubled_close(source: &str, mark: u8, from: usize) -> Option<usize> {
        let bytes = source.as_bytes();
        let mut at = from;
        while at + 1 < bytes.len() {
            if bytes[at] == mark && bytes[at + 1] == mark && bytes.get(at + 2) != Some(&mark) {
                return Some(at);
            }
            at += 1;
        }
        None
    }

    fn is_space_at(&self, at: Option<usize>) -> bool {
        match at {
            None => true,
            Some(at) => self
                .source
                .get(at..)
                .and_then(|rest| rest.chars().next())
                .is_none_or(char::is_whitespace),
        }
    }

    fn space_before(&self, at: usize) -> bool {
        self.source
            .get(..at)
            .and_then(|head| head.chars().next_back())
            .is_none_or(char::is_whitespace)
    }

    fn past_spaces(&self, from: usize) -> usize {
        self.source.get(from..).map_or(from, |rest| {
            rest.char_indices()
                .find(|(_, c)| !c.is_whitespace())
                .map_or(self.source.len(), |(i, _)| from + i)
        })
    }

    fn link_tail(&mut self, at: usize) -> Option<(usize, String)> {
        if let Some((asked, found)) = &self.tail
            && *asked == at
        {
            return found.clone();
        }
        let found = self.scan_link_tail(at);
        self.tail = Some((at, found.clone()));
        found
    }

    fn scan_link_tail(&mut self, at: usize) -> Option<(usize, String)> {
        let source = self.source;
        let rest = source.get(at..)?;
        let mut chars = rest.char_indices().peekable();
        if chars.next()?.1 != '(' {
            return None;
        }
        while chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
            chars.next();
        }
        if chars.peek().is_some_and(|(_, c)| *c == '<') {
            chars.next();
        }
        let mut href = String::new();
        loop {
            match chars.peek().copied() {
                Some((_, '(')) => {
                    let mut inner = String::from("(");
                    chars.next();
                    loop {
                        match chars.next() {
                            Some((_, ')')) => {
                                inner.push(')');
                                break;
                            }
                            Some((_, c)) if c != '(' && !c.is_whitespace() => inner.push(c),
                            _ => return None,
                        }
                    }
                    href.push_str(&inner);
                }
                Some((_, c)) if c != ')' && c != '<' && c != '>' && !c.is_whitespace() => {
                    href.push(c);
                    chars.next();
                }
                _ => break,
            }
        }
        if href.is_empty() {
            return None;
        }
        if chars.peek().is_some_and(|(_, c)| *c == '>') {
            chars.next();
        }
        let mut tail = at + chars.peek().map_or(rest.len(), |(i, _)| *i);
        let spaced = self.past_spaces(tail);
        if spaced > tail
            && self.byte(spaced) == Some(b'"')
            && let Some(close) = self
                .quote
                .search(spaced + 1, |from| Self::char_after(source, b'"', from))
        {
            tail = close + 1;
        }
        let end = self.past_spaces(tail);
        (self.byte(end) == Some(b')')).then(|| (end + 1, href))
    }

    fn doubled(&mut self, at: usize, mark: u8) -> Option<Token> {
        if self.byte(at + 1) != Some(mark) {
            return None;
        }
        let source = self.source;
        let forward = if mark == b'*' {
            &mut self.strong_star
        } else {
            &mut self.strong_under
        };
        let close = forward.search(at + 3, |from| Self::doubled_close(source, mark, from))?;
        let line_end = self.line_end.search(at + 2, |from| {
            source
                .get(from..)?
                .char_indices()
                .find(|(_, c)| is_line_end(*c))
                .map(|(i, _)| i + from)
        });
        if line_end.is_some_and(|end| end < close) {
            return None;
        }
        Some(Token::styled(
            close + 2,
            source.get(at + 2..close)?,
            Style {
                bold: Some(true),
                ..Style::default()
            },
        ))
    }

    fn near(&self, from: usize, close: &str) -> Option<usize> {
        let rest = self.source.as_bytes().get(from..)?;
        let rest = &rest[..rest.len().min(FURTHEST_CLOSE)];
        rest.windows(close.len())
            .position(|found| found == close.as_bytes())
            .map(|found| from + found)
    }

    fn letter_before(&self, at: usize) -> bool {
        self.source[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
    }

    fn letter_at(&self, at: usize) -> bool {
        self.source
            .get(at..)
            .and_then(|rest| rest.chars().next())
            .is_some_and(char::is_alphanumeric)
    }

    fn formula(&self, at: usize) -> Option<Token> {
        if self.source[at..].starts_with("$$") {
            let close = self.near(at + 2, "$$")?;
            return (close > at + 2).then(|| Token::math(close + 2, &self.source[at + 2..close]));
        }
        if self.is_space_at(Some(at + 1)) || self.letter_before(at) {
            return None;
        }
        let close = self.near(at + 1, "$")?;
        let sound = !self.space_before(close)
            && !self.byte(close + 1).is_some_and(|b| b.is_ascii_digit())
            && !self.source[at + 1..close].contains('\n');
        (close > at + 1 && sound).then(|| Token::math(close + 1, &self.source[at + 1..close]))
    }

    fn web_address(&self, at: usize) -> Option<Token> {
        let rest = &self.source[at..];
        if self.letter_before(at) || !(rest.starts_with("https://") || rest.starts_with("http://"))
        {
            return None;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`' | '|'))
            .unwrap_or(rest.len());
        let mut address = &rest[..end];
        loop {
            let unpaired = address.ends_with(')')
                && address.matches(')').count() > address.matches('(').count();
            let shorter =
                address.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '_', ']']);
            let shorter = if unpaired {
                &shorter[..shorter.len().min(address.len() - 1)]
            } else {
                shorter
            };
            if shorter.len() == address.len() {
                break;
            }
            address = shorter;
        }
        markdown_link(address)?;
        Some(Token {
            nested: false,
            extra: Style {
                url: markdown_link(address),
                ..Style::default()
            },
            ..Token::plain(at + address.len(), address.to_owned())
        })
    }

    fn html(&self, at: usize) -> Option<Token> {
        let rest = &self.source[at + 1..];
        if rest.starts_with("http") {
            let token = self.web_address(at + 1)?;
            return (self.byte(token.end) == Some(b'>')).then(|| Token {
                end: token.end + 1,
                ..token
            });
        }
        let tag_end = at + 1 + rest.get(..rest.len().min(12)).unwrap_or(rest).find('>')?;
        let name = self.source[at + 1..tag_end]
            .trim_end_matches('/')
            .trim()
            .to_ascii_lowercase();
        if name == "br" {
            return Some(Token::plain(tag_end + 1, "\n".to_owned()));
        }
        let extra = match name.as_str() {
            "b" | "strong" | "summary" => Style {
                bold: Some(true),
                ..Style::default()
            },
            "i" | "em" => Style {
                italic: Some(true),
                ..Style::default()
            },
            "s" | "del" => Style {
                strike: Some(true),
                ..Style::default()
            },
            "kbd" | "code" => Style {
                code: Some(true),
                ..Style::default()
            },
            "sup" | "sub" | "u" | "mark" | "small" => Style::default(),
            _ => return None,
        };
        let close = format!("</{name}>");
        let to = self.near(tag_end + 1, &close)?;
        let inner = &self.source[tag_end + 1..to];
        let shifted = match name.as_str() {
            "sup" => math::shifted(inner, math::raised),
            "sub" => math::shifted(inner, math::lowered),
            _ => None,
        };
        Some(match shifted {
            Some(shifted) => Token::plain(to + close.len(), shifted),
            None => Token::styled(to + close.len(), inner, extra),
        })
    }

    fn token_at(&mut self, at: usize) -> Option<Token> {
        let source = self.source;
        match self.byte(at)? {
            b'\\' => {
                for (open, close) in [("\\(", "\\)"), ("\\[", "\\]")] {
                    if source[at..].starts_with(open)
                        && let Some(end) = self.near(at + 2, close)
                    {
                        return Some(Token::math(end + 2, &source[at + 2..end]));
                    }
                }
                let next = source.get(at + 1..)?.chars().next()?;
                ESCAPABLE
                    .contains(next)
                    .then(|| Token::plain(at + 1 + next.len_utf8(), next.to_string()))
            }
            b'`' => {
                let close = self
                    .tick
                    .search(at + 1, |from| Self::char_after(source, b'`', from))?;
                (close > at + 1).then(|| Token {
                    extra: Style {
                        code: Some(true),
                        ..Style::default()
                    },
                    ..Token::plain(close + 1, source[at + 1..close].to_owned())
                })
            }
            b'!' if self.byte(at + 1) == Some(b'[') => {
                let mut picture = self.token_at(at + 1)?;
                picture.href.as_ref()?;
                if picture.text.trim().is_empty() {
                    picture.text = "Picture".to_owned();
                }
                Some(picture)
            }
            b'[' => {
                let close = self
                    .bracket
                    .search(at + 1, |from| Self::char_after(source, b']', from))?;
                if close <= at + 1 {
                    return None;
                }
                let text = &source[at + 1..close];
                if let Some(note) = text.strip_prefix('^') {
                    let mark = math::shifted(note, math::raised)?;
                    return Some(Token::plain(close + 1, mark));
                }
                let (end, href) = self.link_tail(close + 1)?;
                Some(Token::link(end, text, href))
            }
            b'~' => {
                let close = (self.byte(at + 1) == Some(b'~') && !self.is_space_at(Some(at + 2)))
                    .then(|| self.near(at + 2, "~~"))??;
                Some(Token::styled(
                    close + 2,
                    &source[at + 2..close],
                    Style {
                        strike: Some(true),
                        ..Style::default()
                    },
                ))
            }
            b'$' => self.formula(at),
            b'<' => self.html(at),
            b'h' => self.web_address(at),
            b'_' => {
                if let Some(strong) = self.doubled(at, b'_') {
                    return Some(strong);
                }
                if self.letter_before(at) || self.is_space_at(Some(at + 1)) {
                    return None;
                }
                let close = self.near(at + 1, "_")?;
                (close > at + 1 && !self.space_before(close) && !self.letter_at(close + 1)).then(
                    || {
                        Token::styled(
                            close + 1,
                            &source[at + 1..close],
                            Style {
                                italic: Some(true),
                                ..Style::default()
                            },
                        )
                    },
                )
            }
            b'*' => {
                if let Some(strong) = self.doubled(at, b'*') {
                    return Some(strong);
                }
                if self.is_space_at(Some(at + 1))
                    || self.byte(at + 1) == Some(b'*')
                    || self.letter_before(at)
                {
                    return None;
                }
                let close = self
                    .star
                    .search(at + 2, |from| Self::char_after(source, b'*', from))?;
                if self.space_before(close) {
                    return None;
                }
                Some(Token::styled(
                    close + 1,
                    &source[at + 1..close],
                    Style {
                        italic: Some(true),
                        ..Style::default()
                    },
                ))
            }
            _ => None,
        }
    }
}

fn push(spans: &mut Vec<Span>, style: &Style, text: &str, extra: &Style) {
    if text.is_empty() {
        return;
    }
    let next = Span {
        text: text.to_owned(),
        bold: extra.bold.or(style.bold).unwrap_or(false),
        italic: extra.italic.or(style.italic).unwrap_or(false),
        code: extra.code.or(style.code).unwrap_or(false),
        strike: extra.strike.or(style.strike).unwrap_or(false),
        url: extra.url.clone().or_else(|| style.url.clone()),
    };
    if let Some(last) = spans.last_mut()
        && last.bold == next.bold
        && last.italic == next.italic
        && last.code == next.code
        && last.strike == next.strike
        && last.url == next.url
    {
        last.text.push_str(text);
        return;
    }
    spans.push(next);
}

fn style_of(span: &Span) -> Style {
    Style {
        bold: span.bold.then_some(true),
        italic: span.italic.then_some(true),
        code: span.code.then_some(true),
        strike: span.strike.then_some(true),
        url: span.url.clone(),
    }
}

fn parse_inline_styled(source: &str, style: &Style, depth: usize) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut scanner = Scanner::new(source);
    let bytes = source.as_bytes();
    let mut text_from = 0;
    let mut at = 0;
    while at < bytes.len() {
        if !matches!(
            bytes[at],
            b'\\' | b'`' | b'!' | b'[' | b'*' | b'_' | b'~' | b'$' | b'<' | b'h'
        ) {
            at += 1;
            continue;
        }
        let Some(token) = scanner.token_at(at) else {
            at += 1;
            continue;
        };
        push(&mut spans, style, &source[text_from..at], &Style::default());
        if token.math {
            for (text, italic) in math::pieces(&math::parse(&token.text)) {
                let extra = Style {
                    italic: Some(italic),
                    ..Style::default()
                };
                push(&mut spans, style, &text, &extra);
            }
        } else if !token.nested {
            push(&mut spans, style, &token.text, &token.extra);
        } else if depth >= MAX_INLINE_DEPTH {
            let extra = match &token.href {
                None => token.extra.clone(),
                Some(href) => Style {
                    url: style.url.clone().or_else(|| markdown_link(href)),
                    ..Style::default()
                },
            };
            push(&mut spans, style, &token.text, &extra);
        } else {
            let inner = match &token.href {
                None => Style {
                    bold: token.extra.bold.or(style.bold),
                    italic: token.extra.italic.or(style.italic),
                    code: token.extra.code.or(style.code),
                    strike: token.extra.strike.or(style.strike),
                    url: style.url.clone(),
                },
                Some(href) => Style {
                    url: style.url.clone().or_else(|| markdown_link(href)),
                    ..style.clone()
                },
            };
            for span in parse_inline_styled(&token.text, &inner, depth + 1) {
                push(&mut spans, style, &span.text, &style_of(&span));
            }
        }
        text_from = token.end;
        at = token.end;
    }
    push(&mut spans, style, &source[text_from..], &Style::default());
    spans
}

pub fn parse_inline(source: &str) -> Vec<Span> {
    parse_inline_styled(source, &Style::default(), 0)
}

fn lead_spaces(line: &str) -> Option<&str> {
    let trimmed = line.trim_start_matches(' ');
    (line.len() - trimmed.len() <= 3).then_some(trimmed)
}

fn fence(line: &str) -> Option<(char, usize, Option<String>)> {
    let rest = lead_spaces(line)?;
    let mark = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let run = rest.chars().take_while(|c| *c == mark).count();
    if run < 3 {
        return None;
    }
    let after = rest[run..].trim_start();
    let language: String = after
        .chars()
        .take_while(|c| *c != '`' && !c.is_whitespace())
        .collect();
    Some((mark, run, (!language.is_empty()).then_some(language)))
}

fn closes_fence(line: &str, mark: char, run: usize) -> bool {
    lead_spaces(line).is_some_and(|rest| {
        let count = rest.chars().take_while(|c| *c == mark).count();
        count >= run && rest[count..].trim().is_empty()
    })
}

fn heading(line: &str) -> Option<(u8, String)> {
    let rest = lead_spaces(line)?;
    let hashes = rest.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let after = &rest[hashes..];
    if !after.is_empty() && !after.starts_with(char::is_whitespace) {
        return None;
    }
    let mut text = after.trim().to_owned();
    let without_hashes = text.trim_end_matches('#');
    if without_hashes.len() < text.len() && without_hashes.ends_with(char::is_whitespace) {
        text = without_hashes.trim_end().to_owned();
    }
    Some((hashes as u8, text))
}

fn is_rule(line: &str) -> bool {
    let Some(rest) = lead_spaces(line) else {
        return false;
    };
    let Some(mark) = rest.chars().next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    let mut marks = 0;
    for c in rest.chars() {
        if c == mark {
            marks += 1;
        } else if !c.is_whitespace() {
            return false;
        }
    }
    marks >= 3
}

fn quote(line: &str) -> Option<String> {
    let rest = lead_spaces(line)?.strip_prefix('>')?;
    let rest = rest
        .strip_prefix(|c: char| c.is_whitespace())
        .unwrap_or(rest);
    Some(rest.to_owned())
}

struct ListMatch {
    marker: Marker,
    indent: usize,
    width: usize,
    text: String,
}

impl ListMatch {
    fn follows(&self, first: &ListMatch) -> bool {
        let numbered = |found: &ListMatch| matches!(found.marker, Marker::Number(_));
        self.indent < first.indent + 2 && numbered(self) == numbered(first)
    }
}

fn indent_of(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

fn outdent(line: &str, width: usize) -> String {
    let mut taken = 0;
    let mut rest = line;
    while taken < width {
        let Some(next) = rest.strip_prefix([' ', '\t']) else {
            break;
        };
        taken += if rest.starts_with('\t') { 4 } else { 1 };
        rest = next;
    }
    format!("{}{rest}", " ".repeat(taken.saturating_sub(width)))
}

fn list_match(line: &str) -> Option<ListMatch> {
    let indent = indent_of(line);
    let body = line.trim_start();
    let bullet = body.strip_prefix(['-', '*', '+', '•']);
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    let (marker, after) = match bullet {
        Some(after) => (Marker::Bullet, after),
        None if (1..=3).contains(&digits) => (
            Marker::Number(format!("{}.", &body[..digits])),
            body[digits..].strip_prefix(['.', ')'])?,
        ),
        None => return None,
    };
    let text = after.trim_start();
    if text.len() == after.len() || text.is_empty() {
        return None;
    }
    let width = (body.chars().count() - text.chars().count()).min(4);
    let ticked = [("[ ] ", false), ("[x] ", true), ("[X] ", true)]
        .into_iter()
        .find_map(|(mark, done)| Some((text.strip_prefix(mark)?, done)));
    Some(match ticked {
        Some((text, done)) => ListMatch {
            marker: Marker::Box(done),
            indent,
            width,
            text: text.to_owned(),
        },
        None => ListMatch {
            marker,
            indent,
            width,
            text: text.to_owned(),
        },
    })
}

fn list(lines: &[&str], at: &mut usize, first: ListMatch, depth: usize) -> Block {
    let mut items = Vec::new();
    let mut current = Some(first);
    let first_again = list_match(lines[*at]);
    while let Some(item) = current.take() {
        let mut body = vec![item.text.clone()];
        *at += 1;
        while *at < lines.len() {
            let line = lines[*at];
            if line.trim().is_empty() {
                let Some(next) = lines[*at..].iter().position(|line| !line.trim().is_empty())
                else {
                    *at = lines.len();
                    break;
                };
                let next = *at + next;
                let inside = indent_of(lines[next]) >= item.indent + 2;
                let sibling = list_match(lines[next])
                    .zip(first_again.as_ref())
                    .is_some_and(|(next, first)| next.follows(first));
                if !inside && !sibling {
                    break;
                }
                if inside {
                    body.push(String::new());
                }
                *at = next;
                continue;
            }
            if indent_of(line) >= item.indent + 2 {
                body.push(outdent(line, item.indent + item.width));
            } else if starts_block(line, true)
                || lines[*at - 1].trim().is_empty()
                || table_at(lines, *at).is_some()
            {
                break;
            } else {
                body.push(line.trim().to_owned());
            }
            *at += 1;
        }
        items.push(ListItem {
            marker: item.marker,
            blocks: parse_blocks(&body.join("\n"), depth + 1),
        });
        current = lines
            .get(*at)
            .and_then(|line| list_match(line))
            .zip(first_again.as_ref())
            .filter(|(next, first)| next.follows(first))
            .map(|(next, _)| next);
    }
    Block::List(items)
}

fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut out = vec![String::new()];
    let mut in_code = false;
    let mut escaped = false;
    for c in line.chars() {
        if c == '|' && !escaped && !in_code {
            out.push(String::new());
            continue;
        }
        if let Some(last) = out.last_mut() {
            if c == '|' && escaped {
                last.pop();
            }
            last.push(c);
        }
        in_code ^= c == '`' && !escaped;
        escaped = c == '\\' && !escaped;
    }
    if out.len() > 1 && out.last().is_some_and(|last| last.trim().is_empty()) {
        out.pop();
    }
    out.iter().map(|cell| cell.trim().to_owned()).collect()
}

fn table_at(lines: &[&str], at: usize) -> Option<(Vec<String>, Vec<Align>)> {
    let (head, rule) = (lines.get(at)?, lines.get(at + 1)?);
    if !head.contains('|') || !rule.contains('-') {
        return None;
    }
    let align = cells(rule)
        .iter()
        .map(|cell| {
            let dashes = cell.trim_matches(':');
            if dashes.is_empty() || !dashes.chars().all(|c| c == '-') {
                return None;
            }
            Some(match (cell.starts_with(':'), cell.ends_with(':')) {
                (true, true) => Align::Center,
                (false, true) => Align::Right,
                _ => Align::Left,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let header = cells(head);
    (header.len() == align.len()).then_some((header, align))
}

fn callout(line: &str) -> Option<Callout> {
    let name = line.trim().strip_prefix("[!")?.strip_suffix(']')?;
    Some(match name.to_ascii_lowercase().as_str() {
        "note" | "info" => Callout::Note,
        "tip" => Callout::Tip,
        "important" => Callout::Important,
        "warning" => Callout::Warning,
        "caution" => Callout::Caution,
        _ => return None,
    })
}

fn formula_block(lines: &[&str], at: usize) -> Option<(math::Math, usize)> {
    let first = lines[at].trim();
    let (open, close) = [("$$", "$$"), ("\\[", "\\]")]
        .into_iter()
        .find(|(open, _)| first.starts_with(open))?;
    let mut body = String::new();
    for (index, line) in lines[at..].iter().enumerate() {
        let line = line.trim();
        let line = if index == 0 {
            &line[open.len()..]
        } else {
            line
        };
        if let Some((last, after)) = line.split_once(close) {
            if !after.trim_matches(['.', ',', ' ']).is_empty() {
                return None;
            }
            body.push_str(last);
            return Some((math::parse(&body), at + index + 1));
        }
        body.push_str(line);
        body.push(' ');
    }
    (at + 1 < lines.len()).then(|| (math::parse(&body), lines.len()))
}

fn starts_block(line: &str, quotes: bool) -> bool {
    fence(line).is_some()
        || heading(line).is_some()
        || is_rule(line)
        || (quotes && quote(line).is_some())
        || list_match(line).is_some()
        || line.trim_start().starts_with("$$")
        || line.trim_start().starts_with("\\[")
}

fn definition(line: &str) -> Option<(&str, &str)> {
    let (name, rest) = lead_spaces(line)?.strip_prefix('[')?.split_once("]:")?;
    let rest = rest.trim();
    (!name.is_empty() && !name.contains([']', '[']) && !rest.is_empty()).then_some((name, rest))
}

fn without_definitions(source: &str) -> (String, Vec<(String, Vec<Span>)>) {
    let mut links = Vec::new();
    let mut notes = Vec::new();
    let mut kept = Vec::new();
    let mut open: Option<(char, usize)> = None;
    for line in source.split('\n') {
        match (open, fence(line)) {
            (Some((mark, run)), _) if closes_fence(line, mark, run) => open = None,
            (None, Some((mark, run, _))) => open = Some((mark, run)),
            _ => {}
        }
        match definition(line).filter(|_| open.is_none()) {
            Some((name, text)) if name.starts_with('^') => {
                let name = &name[1..];
                let mark = math::shifted(name, math::raised).unwrap_or_else(|| name.to_owned());
                notes.push((mark, parse_inline(text)));
            }
            Some((name, text)) if markdown_link(first_word(text)).is_some() => {
                links.push((name.to_lowercase(), first_word(text).to_owned()));
            }
            _ => kept.push(line),
        }
    }
    let mut kept = kept.join("\n");
    for (name, address) in links.iter().take(64) {
        for written in [name.clone(), name.to_uppercase()] {
            kept = kept.replace(&format!("][{written}]"), &format!("]({address})"));
        }
    }
    (kept, notes)
}

fn first_word(text: &str) -> &str {
    let word = text.split_whitespace().next().unwrap_or("");
    word.trim_matches(['<', '>'])
}

pub fn parse_markdown(source: &str) -> Vec<Block> {
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let (source, notes) = without_definitions(&source);
    let mut blocks = parse_blocks(&source, 0);
    if !notes.is_empty() {
        blocks.push(Block::Footnotes(notes));
    }
    blocks
}

fn parse_blocks(source: &str, depth: usize) -> Vec<Block> {
    let deeper = depth < MAX_DEPTH;
    let lines: Vec<&str> = source.split('\n').collect();
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() || matches!(line.trim(), "<details>" | "</details>") {
            at += 1;
            continue;
        }
        if let Some((mark, run, language)) = fence(line) {
            let indent = indent_of(line);
            let mut body = Vec::new();
            at += 1;
            while at < lines.len() && !closes_fence(lines[at], mark, run) {
                body.push(outdent(lines[at], indent));
                at += 1;
            }
            at += 1;
            let text = body.join("\n");
            blocks.push(match language.as_deref() {
                Some("math" | "latex" | "tex" | "katex") => Block::Math(math::parse(&text)),
                _ => Block::Code {
                    colours: code::coloured(&text, language.as_deref()),
                    text,
                    language,
                },
            });
            continue;
        }
        if let Some((formula, next)) = formula_block(&lines, at) {
            blocks.push(Block::Math(formula));
            at = next;
            continue;
        }
        if let Some((level, text)) = heading(line) {
            blocks.push(Block::Heading {
                level,
                spans: parse_inline(&text),
            });
            at += 1;
            continue;
        }
        if is_rule(line) {
            blocks.push(Block::Rule);
            at += 1;
            continue;
        }
        if let Some((header, align)) = table_at(&lines, at) {
            at += 2;
            let mut rows = Vec::new();
            while at < lines.len() && lines[at].contains('|') {
                let mut row: Vec<Cell> = cells(lines[at]).iter().map(|c| parse_inline(c)).collect();
                row.resize(align.len(), Cell::new());
                rows.push(row);
                at += 1;
            }
            blocks.push(Block::Table(Table {
                align,
                header: header.iter().map(|cell| parse_inline(cell)).collect(),
                rows,
            }));
            continue;
        }
        if deeper && quote(line).is_some() {
            let mut inner = Vec::new();
            while at < lines.len() {
                let Some(text) = quote(lines[at]) else {
                    break;
                };
                inner.push(text);
                at += 1;
            }
            blocks.push(match callout(&inner[0]) {
                Some(kind) => Block::Callout(kind, parse_blocks(&inner[1..].join("\n"), depth + 1)),
                None => Block::Quote(parse_blocks(&inner.join("\n"), depth + 1)),
            });
            continue;
        }
        if deeper && let Some(first) = list_match(line) {
            blocks.push(list(&lines, &mut at, first, depth));
            continue;
        }
        let mut paragraph = String::new();
        loop {
            let line = lines[at];
            let hard = line.ends_with("  ") || line.ends_with('\\');
            paragraph.push_str(line.trim().trim_end_matches('\\'));
            at += 1;
            let goes_on = lines.get(at).is_some_and(|next| !next.trim().is_empty())
                && !starts_block(lines[at], deeper)
                && table_at(&lines, at).is_none();
            if !goes_on {
                break;
            }
            paragraph.push(if hard { '\n' } else { ' ' });
        }
        blocks.push(Block::Paragraph(parse_inline(&paragraph)));
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_keep_only_web_urls_and_escape_non_ascii() {
        assert_eq!(
            markdown_link("https://a.b/é").as_deref(),
            Some("https://a.b/%C3%A9")
        );
        assert!(markdown_link("https://u@a.b").is_none());
        assert!(markdown_link("javascript:alert(1)").is_none());
        assert!(markdown_link("https://a.b:0/").is_none());
    }

    fn span(text: &str) -> Span {
        Span {
            text: text.into(),
            ..Span::default()
        }
    }

    #[test]
    fn inline_styles_links_and_escapes() {
        let spans = parse_inline("a **b** *c* `d` [e](https://x.y) \\*f");
        assert_eq!(spans[0], span("a "));
        assert!(spans[1].bold && spans[1].text == "b");
        assert!(spans[3].italic && spans[3].text == "c");
        assert!(spans[5].code && spans[5].text == "d");
        assert_eq!(spans[7].url.as_deref(), Some("https://x.y"));
        assert_eq!(spans[8], span(" *f"));
        assert_eq!(parse_inline("[x](javascript:y)")[0].url, None);
        assert_eq!(parse_inline("* not italic")[0], span("* not italic"));
        let titled = parse_inline("[t](https://a.b \"title\")");
        assert_eq!(titled[0].url.as_deref(), Some("https://a.b"));
    }

    #[test]
    fn many_links_parse_in_linear_time() {
        let source = "[a](https://x.y) \"".repeat(12_000);
        let started = std::time::Instant::now();
        let spans = parse_inline(&source);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(spans.iter().filter(|s| s.url.is_some()).count(), 12_000);
    }

    #[test]
    fn brackets_sharing_one_close_parse_a_broken_link_once() {
        let half = 16_384;
        let source = format!("{}](<{}", "[".repeat(half), "a".repeat(half));
        assert!(source.len() > 32_768);
        let started = std::time::Instant::now();
        let spans = parse_inline(&source);
        assert!(
            started.elapsed() < std::time::Duration::from_millis(250),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(spans, vec![span(&source)]);
    }

    #[test]
    fn blocks_cover_every_kind() {
        let blocks = parse_markdown(
            "# Title #\n\npara\nline\n\n- one\n  more\n  - two\n1. first\n\n> quote\n\n---\n```rs\ncode\n```\n####### seven",
        );
        assert_eq!(
            blocks[0],
            Block::Heading {
                level: 1,
                spans: vec![span("Title")]
            }
        );
        assert_eq!(blocks[1], Block::Paragraph(vec![span("para line")]));
        let Block::List(items) = &blocks[2] else {
            panic!("list")
        };
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].marker, Marker::Bullet);
        assert_eq!(items[0].blocks[0], Block::Paragraph(vec![span("one more")]));
        assert!(matches!(&items[0].blocks[1], Block::List(inner) if inner.len() == 1));
        assert!(
            matches!(&blocks[3], Block::List(items) if items[0].marker == Marker::Number("1.".into()))
        );
        assert_eq!(
            blocks[4],
            Block::Quote(vec![Block::Paragraph(vec![span("quote")])])
        );
        assert_eq!(blocks[5], Block::Rule);
        assert_eq!(
            blocks[6],
            Block::Code {
                text: "code".into(),
                language: Some("rs".into()),
                colours: code::coloured("code", Some("rs")),
            }
        );
        assert_eq!(blocks[7], Block::Paragraph(vec![span("####### seven")]));
    }
    fn words(source: &str) -> String {
        parse_inline(source)
            .into_iter()
            .map(|span| span.text)
            .collect()
    }

    #[test]
    fn money_sums_and_names_stay_as_written() {
        for text in [
            "$5 and $6",
            "$5-$6 (or $7)",
            "2*3*4",
            "snake_case_name",
            "a < b > c",
        ] {
            assert_eq!(parse_inline(text), vec![span(text)]);
        }
    }

    #[test]
    fn inline_formulas_tags_notes_and_bare_addresses() {
        assert_eq!(words(r"so $x^2$ and \(\frac{1}{2}\)"), "so x² and 1/2");
        assert_eq!(words("H<sub>2</sub>O<br>m<sup>2</sup>[^1]"), "H₂O\nm²¹");
        assert!(parse_inline("~~old~~")[0].strike);
        assert!(parse_inline("_soft_")[0].italic);
        assert!(parse_inline("<kbd>Esc</kbd>")[0].code);
        let spans = parse_inline("see https://a.b/c_(d), or <https://x.y>.");
        assert_eq!(spans[1].url.as_deref(), Some("https://a.b/c_(d)"));
        assert_eq!(spans[2], span(", or "));
        assert_eq!(spans[3].text, "https://x.y");
        let picture = &parse_inline("![A cat](https://a.b/c.png)")[0];
        assert_eq!(
            (picture.text.as_str(), picture.url.as_deref()),
            ("A cat", Some("https://a.b/c.png"))
        );
    }

    #[test]
    fn tables_keep_their_columns() {
        let blocks = parse_markdown("| a | b |\n|:-:|--:|\n| `x|y` | 2 \\| 3 |\n| only |\n\nafter");
        let Block::Table(table) = &blocks[0] else {
            panic!("table")
        };
        assert_eq!(table.align, [Align::Center, Align::Right]);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[0][0][0].text, "x|y");
        assert_eq!(table.rows[0][1][0].text, "2 | 3");
        assert!(table.rows[1][1].is_empty());
        assert_eq!(blocks[1], Block::Paragraph(vec![span("after")]));
    }

    #[test]
    fn lists_hold_boxes_code_and_loose_items() {
        let blocks = parse_markdown(
            "1. one\n\n   ```py\n   if x:\n       y\n   ```\n\n2. two\n   - [x] done\n   - [ ] not yet\n\nend",
        );
        let Block::List(items) = &blocks[0] else {
            panic!("list")
        };
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0].blocks[1],
            Block::Code {
                text: "if x:\n    y".into(),
                language: Some("py".into()),
                colours: code::coloured("if x:\n    y", Some("py")),
            }
        );
        let Block::List(boxes) = &items[1].blocks[1] else {
            panic!("boxes")
        };
        assert_eq!(boxes[0].marker, Marker::Box(true));
        assert_eq!(boxes[1].marker, Marker::Box(false));
        assert_eq!(blocks[1], Block::Paragraph(vec![span("end")]));
    }

    #[test]
    fn callouts_formulas_and_notes_are_found() {
        let blocks = parse_markdown(
            "> [!TIP]\n> Save it\n\n$$\n\\frac{1}{2}\n$$\n\\[ x \\]\n\nSee [it][a][^1]\n\n[a]: https://a.b\n[^1]: Source",
        );
        assert!(matches!(&blocks[0], Block::Callout(Callout::Tip, inner) if inner.len() == 1));
        assert!(matches!(&blocks[1], Block::Math(math::Math::Fraction(..))));
        assert!(matches!(&blocks[2], Block::Math(math::Math::Variable(x)) if x == "x"));
        assert!(
            matches!(&blocks[3], Block::Paragraph(spans) if spans[1].url.as_deref() == Some("https://a.b"))
        );
        assert_eq!(
            blocks[4],
            Block::Footnotes(vec![("¹".into(), vec![span("Source")])])
        );
    }

    #[test]
    fn every_half_of_an_answer_can_be_drawn() {
        let source = "# T\n- a\n  - b\n\n| a | b |\n|--|--|\n| 1 | $x^{2$ |\n> [!NOTE]\n> é\n$$\\frac{1}{é}$$\n```py\nx\n```\n~~s~~ <b>b</b> https://é.b";
        for (end, _) in source.char_indices() {
            parse_markdown(&source[..end]);
        }
        parse_markdown(&"> - ".repeat(2000));
        parse_markdown(&"- ".repeat(2000));
    }
}
