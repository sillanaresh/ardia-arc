#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Keyword,
    Text,
    Comment,
    Number,
    Key,
    Tag,
    Added,
    Removed,
}

pub const MAX_COLOURED: usize = 30_000;

struct Syntax {
    keywords: &'static str,
    line_comment: &'static str,
    block_comment: Option<(&'static str, &'static str)>,
    quotes: &'static str,
    long_quotes: &'static str,
    any_case: bool,
    shell: bool,
}

const C_LIKE: Syntax = Syntax {
    keywords: "",
    line_comment: "//",
    block_comment: Some(("/*", "*/")),
    quotes: "\"'",
    long_quotes: "",
    any_case: false,
    shell: false,
};

const PYTHON: &str = " and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return self True try while with yield ";
const SCRIPT: &str = " abstract as async await break case catch class const continue default delete do else enum export extends false finally for from function if implements import in instanceof interface let new null of private protected public readonly return static super switch this throw true try type typeof undefined var void while yield ";
const SWIFT: &str = " actor as async await break case catch class continue default defer do else enum extension false fileprivate final for func guard if import in init inout internal is let nil open override private protocol public repeat return self Self some static struct super switch throw throws true try typealias var weak where while ";
const RUST: &str = " as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while ";
const GO: &str = " break case chan const continue default defer else fallthrough false for func go goto if import interface map nil package range return select struct switch true type var ";
const C_FAMILY: &str = " abstract auto bool break case catch char class const continue default delete do double else enum extends false final float for fun if implements import include int interface long namespace new null nullptr override package private protected public return short signed sizeof static string struct super switch template this throw true try typedef unsigned using val var virtual void volatile while ";
const SHELL: &str = " alias case cd do done echo elif else esac exit export fi for function if in local return set source then unset until while ";
const SQL: &str = " add all alter and as asc begin between by case commit count create delete desc distinct drop else end exists from group having if in index inner insert into is join key left like limit not null offset on or order outer primary references right rollback select set table then union update values when where with ";

enum Grammar {
    Code(Syntax),
    Json,
    Yaml,
    Markup,
    Css,
    Diff,
}

fn grammar(name: &str) -> Option<Grammar> {
    Some(match name {
        "python" | "py" => Grammar::Code(Syntax {
            keywords: PYTHON,
            line_comment: "#",
            block_comment: None,
            ..C_LIKE
        }),
        "javascript" | "js" | "jsx" | "typescript" | "ts" | "tsx" | "node" => {
            Grammar::Code(Syntax {
                keywords: SCRIPT,
                long_quotes: "`",
                ..C_LIKE
            })
        }
        "swift" => Grammar::Code(Syntax {
            keywords: SWIFT,
            quotes: "\"",
            ..C_LIKE
        }),
        "rust" | "rs" => Grammar::Code(Syntax {
            keywords: RUST,
            quotes: "\"",
            ..C_LIKE
        }),
        "go" | "golang" => Grammar::Code(Syntax {
            keywords: GO,
            long_quotes: "`",
            ..C_LIKE
        }),
        "c" | "h" | "cpp" | "c++" | "cc" | "java" | "kotlin" | "kt" | "csharp" | "cs" | "c#" => {
            Grammar::Code(Syntax {
                keywords: C_FAMILY,
                ..C_LIKE
            })
        }
        "bash" | "sh" | "shell" | "zsh" | "console" => Grammar::Code(Syntax {
            keywords: SHELL,
            line_comment: "#",
            block_comment: None,
            long_quotes: "\"'",
            shell: true,
            ..C_LIKE
        }),
        "sql" | "postgresql" | "postgres" | "mysql" | "sqlite" => Grammar::Code(Syntax {
            keywords: SQL,
            line_comment: "--",
            any_case: true,
            ..C_LIKE
        }),
        "json" | "jsonc" => Grammar::Json,
        "yaml" | "yml" => Grammar::Yaml,
        "html" | "htm" | "xml" | "svg" => Grammar::Markup,
        "css" | "scss" => Grammar::Css,
        "diff" | "patch" => Grammar::Diff,
        _ => return None,
    })
}

pub fn coloured(code: &str, language: Option<&str>) -> Vec<(usize, Kind)> {
    let grammar = language
        .filter(|_| code.len() <= MAX_COLOURED)
        .and_then(|name| grammar(&name.to_lowercase()));
    let mut scanner = Scanner {
        code,
        at: 0,
        out: Vec::new(),
    };
    match grammar {
        Some(Grammar::Code(syntax)) => scanner.code(&syntax, code.len()),
        Some(Grammar::Json) => scanner.json(),
        Some(Grammar::Yaml) => scanner.yaml(),
        Some(Grammar::Markup) => scanner.markup(),
        Some(Grammar::Css) => scanner.css(),
        Some(Grammar::Diff) => scanner.diff(),
        None => {}
    }
    scanner.take_to(code.len(), Kind::Plain);
    scanner.out
}

struct Scanner<'a> {
    code: &'a str,
    at: usize,
    out: Vec<(usize, Kind)>,
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn word_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

impl<'a> Scanner<'a> {
    fn rest(&self) -> &'a str {
        &self.code[self.at..]
    }

    fn after(&self, at: usize) -> &'a str {
        self.code.get(at..).unwrap_or("")
    }

    fn take_to(&mut self, end: usize, kind: Kind) {
        let end = end.min(self.code.len());
        if end <= self.at {
            return;
        }
        let len = end - self.at;
        self.at = end;
        match self.out.last_mut() {
            Some((last, same)) if *same == kind => *last += len,
            _ => self.out.push((len, kind)),
        }
    }

    fn line_end(&self) -> usize {
        self.rest()
            .find('\n')
            .map_or(self.code.len(), |end| self.at + end)
    }

    fn past(&self, close: &str, from: usize) -> usize {
        self.after(from)
            .find(close)
            .map_or(self.code.len(), |end| from + end + close.len())
    }

    fn while_end(&self, from: usize, keep: impl Fn(char) -> bool) -> usize {
        let rest = self.after(from);
        from + rest.find(|c| !keep(c)).unwrap_or(rest.len())
    }

    fn text_end(&self, quote: char, long: bool) -> usize {
        let triple: String = [quote; 3].iter().collect();
        if self.rest().starts_with(&triple) {
            return self.past(&triple, self.at + 3);
        }
        let mut escaped = false;
        for (index, c) in self.rest().char_indices().skip(1) {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == quote {
                return self.at + index + 1;
            } else if c == '\n' && !long {
                return self.at + index;
            }
        }
        self.code.len()
    }

    fn number_end(&self, from: usize) -> usize {
        let mut end = from;
        let mut rest = self.after(from).chars().peekable();
        while let Some(c) = rest.next() {
            let goes_on = word(c) || (c == '.' && rest.peek().is_some_and(char::is_ascii_digit));
            if !goes_on {
                break;
            }
            end += c.len_utf8();
        }
        end
    }

    fn names_a_key(&self, end: usize) -> bool {
        self.after(end)
            .trim_start_matches([' ', '\t'])
            .starts_with(':')
    }

    fn code(&mut self, syntax: &Syntax, until: usize) {
        while self.at < until {
            let rest = self.rest();
            let Some(c) = rest.chars().next() else { break };
            let next = rest.chars().nth(1);
            let after_space = self.code[..self.at]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace);
            if rest.starts_with(syntax.line_comment) && (syntax.line_comment != "#" || after_space)
            {
                self.take_to(self.line_end(), Kind::Comment);
            } else if let Some((open, close)) = syntax.block_comment
                && rest.starts_with(open)
            {
                self.take_to(self.past(close, self.at + open.len()), Kind::Comment);
            } else if syntax.quotes.contains(c) || syntax.long_quotes.contains(c) {
                self.take_to(self.text_end(c, syntax.long_quotes.contains(c)), Kind::Text);
            } else if syntax.shell && c == '$' && next.is_some_and(|c| word_start(c) || c == '{') {
                let end = if next == Some('{') {
                    self.past("}", self.at).min(self.line_end())
                } else {
                    self.while_end(self.at + 1, word)
                };
                self.take_to(end, Kind::Key);
            } else if c.is_ascii_digit() {
                self.take_to(self.number_end(self.at), Kind::Number);
            } else if word_start(c) {
                let end = self.while_end(self.at, word);
                let name = &self.code[self.at..end];
                let wanted = if syntax.any_case {
                    format!(" {} ", name.to_lowercase())
                } else {
                    format!(" {name} ")
                };
                let kind = if syntax.keywords.contains(&wanted) {
                    Kind::Keyword
                } else {
                    Kind::Plain
                };
                self.take_to(end, kind);
            } else {
                self.take_to(self.at + c.len_utf8(), Kind::Plain);
            }
        }
    }

    fn json(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            if c == '"' {
                let end = self.text_end(c, false);
                let kind = if self.names_a_key(end) {
                    Kind::Key
                } else {
                    Kind::Text
                };
                self.take_to(end, kind);
            } else if self.rest().starts_with("//") {
                self.take_to(self.line_end(), Kind::Comment);
            } else if c.is_ascii_digit() || c == '-' {
                self.take_to(self.number_end(self.at + 1), Kind::Number);
            } else if c.is_alphabetic() {
                let end = self.while_end(self.at, char::is_alphabetic);
                let known = matches!(&self.code[self.at..end], "true" | "false" | "null");
                self.take_to(end, if known { Kind::Keyword } else { Kind::Plain });
            } else {
                self.take_to(self.at + c.len_utf8(), Kind::Plain);
            }
        }
    }

    fn yaml(&mut self) {
        let syntax = Syntax {
            keywords: " true false null yes no on off ",
            line_comment: "#",
            block_comment: None,
            ..C_LIKE
        };
        while self.at < self.code.len() {
            let end = self.line_end();
            self.take_to(
                self.while_end(self.at, |c| c == ' ' || c == '-').min(end),
                Kind::Plain,
            );
            let key = self.while_end(self.at, |c| word(c) || c == '-' || c == '.');
            let mark = self.after(key);
            if key > self.at && (mark.starts_with(": ") || mark.starts_with(":\n") || mark == ":") {
                self.take_to(key, Kind::Key);
            }
            self.code(&syntax, end);
            self.take_to(end + 1, Kind::Plain);
        }
    }

    fn markup(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            let next = self.rest().chars().nth(1);
            if self.rest().starts_with("<!--") {
                self.take_to(self.past("-->", self.at + 4), Kind::Comment);
            } else if c == '<' && next.is_some_and(|c| word_start(c) || "/!?".contains(c)) {
                self.tag();
            } else {
                self.take_to(self.at + c.len_utf8(), Kind::Plain);
            }
        }
    }

    fn tag(&mut self) {
        let first: usize = self.rest().chars().take(2).map(char::len_utf8).sum();
        let name = self.while_end(self.at + first, |c| {
            !c.is_whitespace() && c != '>' && c != '/'
        });
        self.take_to(name, Kind::Tag);
        while let Some(c) = self.rest().chars().next() {
            if c == '>' {
                return self.take_to(self.at + 1, Kind::Tag);
            }
            if self.rest().starts_with("/>") {
                return self.take_to(self.at + 2, Kind::Tag);
            }
            if c == '"' || c == '\'' {
                self.take_to(self.text_end(c, true), Kind::Text);
            } else if word_start(c) {
                let end = self.while_end(self.at, |c| word(c) || c == '-' || c == ':');
                self.take_to(end, Kind::Key);
            } else {
                self.take_to(self.at + c.len_utf8(), Kind::Plain);
            }
        }
    }

    fn css(&mut self) {
        let name = |c: char| word(c) || c == '-';
        while let Some(c) = self.rest().chars().next() {
            if self.rest().starts_with("/*") {
                self.take_to(self.past("*/", self.at + 2), Kind::Comment);
            } else if c == '"' || c == '\'' {
                self.take_to(self.text_end(c, false), Kind::Text);
            } else if c == '#' || c.is_ascii_digit() {
                self.take_to(self.number_end(self.at + 1), Kind::Number);
            } else if c == '@' {
                self.take_to(self.while_end(self.at + 1, name), Kind::Keyword);
            } else if word_start(c) || c == '-' {
                let end = self.while_end(self.at, name);
                let kind = if self.names_a_key(end) {
                    Kind::Key
                } else {
                    Kind::Plain
                };
                self.take_to(end, kind);
            } else {
                self.take_to(self.at + c.len_utf8(), Kind::Plain);
            }
        }
    }

    fn diff(&mut self) {
        while self.at < self.code.len() {
            let line = self.rest();
            let kind = if line.starts_with("@@") {
                Kind::Keyword
            } else if line.starts_with("+++") || line.starts_with("---") {
                Kind::Comment
            } else if line.starts_with('+') {
                Kind::Added
            } else if line.starts_with('-') {
                Kind::Removed
            } else {
                Kind::Plain
            };
            self.take_to(self.line_end() + 1, kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(code: &'a str, language: &str, kind: Kind) -> Vec<&'a str> {
        let mut at = 0;
        let mut out = Vec::new();
        for (len, seen) in coloured(code, Some(language)) {
            if seen == kind {
                out.push(&code[at..at + len]);
            }
            at += len;
        }
        assert_eq!(at, code.len());
        out
    }

    #[test]
    fn each_language_finds_its_own_words() {
        let python = "def go(x): # why\n    return \"é\\\"\" + 1.5";
        assert_eq!(found(python, "python", Kind::Keyword), ["def", "return"]);
        assert_eq!(found(python, "py", Kind::Comment), ["# why"]);
        assert_eq!(found(python, "py", Kind::Text), ["\"é\\\"\""]);
        assert_eq!(found(python, "py", Kind::Number), ["1.5"]);
        assert_eq!(
            found("{\"a\": \"b\", \"c\": null}", "json", Kind::Key),
            ["\"a\"", "\"c\""]
        );
        assert_eq!(
            found("SELECT a FROM b -- x", "sql", Kind::Keyword),
            ["SELECT", "FROM"]
        );
        assert_eq!(
            found("<a href=\"x\">é</a>", "html", Kind::Tag),
            ["<a", ">", "</a>"]
        );
        assert_eq!(found("a: 1\nb-c: yes", "yaml", Kind::Key), ["a", "b-c"]);
        assert_eq!(found("+new\n-old\n same", "diff", Kind::Added), ["+new\n"]);
        assert_eq!(found("echo $HOME a#b # c", "bash", Kind::Key), ["$HOME"]);
        assert_eq!(found("a { color: #fff }", "css", Kind::Key), ["color"]);
    }

    #[test]
    fn half_written_code_never_stops_the_reader() {
        for language in [
            "js", "json", "yaml", "html", "css", "diff", "bash", "nothing",
        ] {
            for code in [
                "\"",
                "'é\\",
                "/*",
                "<!--",
                "<é",
                "${é",
                "`",
                "@",
                "-",
                "#",
                "é: \"\"\"",
            ] {
                found(code, language, Kind::Plain);
            }
        }
    }
}
