#[derive(Clone, Debug, PartialEq)]
pub enum Math {
    Text(String),
    Variable(String),
    Row(Vec<Math>),
    Fraction(Box<Math>, Box<Math>),
    Root(Option<Box<Math>>, Box<Math>),
    Scripts {
        base: Box<Math>,
        above: Option<Box<Math>>,
        below: Option<Box<Math>>,
        stacked: bool,
    },
    Fenced(String, Box<Math>, String),
    Grid {
        rows: Vec<Vec<Math>>,
        aligned: bool,
    },
    Boxed(Box<Math>),
}

const MAX_DEPTH: usize = 24;

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Command(String),
    Open,
    Close,
    Raise,
    Lower,
    Cell,
    Line,
    Space,
    Char(char),
}

fn tokens(source: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.peek().copied() {
                Some('\\') => {
                    chars.next();
                    Token::Line
                }
                Some(next) if next.is_ascii_alphabetic() => {
                    let mut name = String::new();
                    while let Some(letter) = chars.next_if(|c| c.is_ascii_alphabetic()) {
                        name.push(letter);
                    }
                    Token::Command(name)
                }
                Some(next) => {
                    chars.next();
                    Token::Command(next.to_string())
                }
                None => break,
            },
            '{' => Token::Open,
            '}' => Token::Close,
            '^' => Token::Raise,
            '_' => Token::Lower,
            '&' => Token::Cell,
            '~' => Token::Space,
            c if c.is_whitespace() => Token::Space,
            c => Token::Char(c),
        });
    }
    out
}

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "Re" => "ℜ",
        "Im" => "ℑ",
        "aleph" => "ℵ",
        "emptyset" | "varnothing" => "∅",
        "forall" => "∀",
        "exists" => "∃",
        "neg" | "lnot" => "¬",
        "angle" => "∠",
        "degree" => "°",
        "prime" => "′",
        "ldots" | "dots" | "dotsc" => "…",
        "cdots" | "dotsb" => "⋯",
        "vdots" => "⋮",
        "ddots" => "⋱",
        "therefore" => "∴",
        "because" => "∵",
        "top" => "⊤",
        "bot" => "⊥",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "lbrace" | "{" => "{",
        "rbrace" | "}" => "}",
        "lvert" | "rvert" | "vert" => "|",
        "lVert" | "rVert" | "Vert" | "|" => "‖",
        "%" => "%",
        "$" => "$",
        "#" => "#",
        "&" => "&",
        "_" => "_",
        _ => return None,
    })
}

fn relation(name: &str) -> Option<&'static str> {
    Some(match name {
        "times" => "×",
        "cdot" => "·",
        "div" => "÷",
        "pm" => "±",
        "mp" => "∓",
        "ast" => "∗",
        "star" => "⋆",
        "circ" => "∘",
        "bullet" => "•",
        "oplus" => "⊕",
        "otimes" => "⊗",
        "leq" | "le" | "leqslant" => "≤",
        "geq" | "ge" | "geqslant" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "cong" => "≅",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "in" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "supset" => "⊃",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "setminus" => "∖",
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "to" | "rightarrow" => "→",
        "longrightarrow" => "⟶",
        "leftarrow" | "gets" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" | "implies" | "Longrightarrow" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "perp" => "⊥",
        "parallel" => "∥",
        "mid" => "∣",
        "models" => "⊨",
        "vdash" => "⊢",
        _ => return None,
    })
}

fn large(name: &str) -> Option<&'static str> {
    Some(match name {
        "sum" => "∑",
        "prod" => "∏",
        "coprod" => "∐",
        "bigcup" => "⋃",
        "bigcap" => "⋂",
        "int" => "∫",
        "iint" => "∬",
        "iiint" => "∭",
        "oint" => "∮",
        "lim" => "lim",
        "limsup" => "lim sup",
        "liminf" => "lim inf",
        "max" => "max",
        "min" => "min",
        "sup" => "sup",
        "inf" => "inf",
        "argmax" => "arg max",
        "argmin" => "arg min",
        _ => return None,
    })
}

fn function(name: &str) -> bool {
    matches!(
        name,
        "sin"
            | "cos"
            | "tan"
            | "cot"
            | "sec"
            | "csc"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "log"
            | "ln"
            | "lg"
            | "exp"
            | "det"
            | "dim"
            | "ker"
            | "gcd"
            | "deg"
            | "arg"
            | "hom"
            | "Pr"
    )
}

fn accent(name: &str) -> Option<char> {
    Some(match name {
        "hat" | "widehat" => '\u{0302}',
        "bar" | "overline" => '\u{0304}',
        "vec" | "overrightarrow" => '\u{20D7}',
        "tilde" | "widetilde" => '\u{0303}',
        "dot" => '\u{0307}',
        "ddot" => '\u{0308}',
        "underline" => '\u{0332}',
        _ => return None,
    })
}

fn blackboard(c: char) -> char {
    match c {
        'C' => 'ℂ',
        'E' => '𝔼',
        'F' => '𝔽',
        'N' => 'ℕ',
        'P' => 'ℙ',
        'Q' => 'ℚ',
        'R' => 'ℝ',
        'Z' => 'ℤ',
        other => other,
    }
}

fn takes_limits(base: &Math) -> bool {
    const WORDS: [&str; 8] = [
        "lim", "lim sup", "lim inf", "max", "min", "sup", "inf", "arg max",
    ];
    matches!(base, Math::Text(text)
        if matches!(text.as_str(), "∑" | "∏" | "∐" | "⋃" | "⋂" | "arg min")
            || WORDS.contains(&text.as_str()))
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    depth: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Until {
    End,
    Close,
    Right,
    Bracket,
    Cell,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        token
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(&Token::Space) {
            self.at += 1;
        }
    }

    fn stops(&self, until: Until) -> bool {
        match self.peek() {
            None => true,
            Some(Token::Close) => until != Until::End,
            Some(Token::Command(name)) if name == "right" => until == Until::Right,
            Some(Token::Command(name)) if name == "end" => until == Until::Cell,
            Some(Token::Cell | Token::Line) => until == Until::Cell,
            Some(Token::Char(']')) => until == Until::Bracket,
            _ => false,
        }
    }

    fn row(&mut self, until: Until, tight: bool) -> Math {
        let mut out: Vec<Math> = Vec::new();
        if self.depth >= MAX_DEPTH {
            while !self.stops(until) {
                self.at += 1;
            }
            return Math::Row(out);
        }
        self.depth += 1;
        let mut wants_operand = true;
        while !self.stops(until) {
            match self.peek() {
                Some(Token::Raise | Token::Lower) => {
                    let raised = self.next() == Some(Token::Raise);
                    let script = Box::new(self.argument(true));
                    let last = out.pop();
                    let open = matches!(&last, Some(Math::Scripts { above, below, .. })
                        if if raised { above.is_none() } else { below.is_none() });
                    let (base, mut above, mut below, stacked) = match last {
                        Some(Math::Scripts {
                            base,
                            above,
                            below,
                            stacked,
                        }) if open => (base, above, below, stacked),
                        last => {
                            let base = last.unwrap_or_else(|| Math::Row(Vec::new()));
                            let stacked = takes_limits(&base);
                            (Box::new(base), None, None, stacked)
                        }
                    };
                    if raised {
                        above = Some(script);
                    } else {
                        below = Some(script);
                    }
                    out.push(Math::Scripts {
                        base,
                        above,
                        below,
                        stacked,
                    });
                    wants_operand = false;
                }
                Some(Token::Space) => self.at += 1,
                _ => {
                    let Some(atom) = self.atom(tight, wants_operand) else {
                        continue;
                    };
                    wants_operand = matches!(&atom, Math::Text(text) if text.ends_with(' ') || matches!(text.as_str(), "(" | "[" | "{" | "," | ", " | "=" | "|"));
                    out.push(atom);
                }
            }
        }
        self.depth -= 1;
        if out.len() == 1 {
            return out.remove(0);
        }
        Math::Row(out)
    }

    fn argument(&mut self, tight: bool) -> Math {
        self.skip_spaces();
        match self.peek() {
            Some(Token::Open) => {
                self.at += 1;
                let inner = self.row(Until::Close, tight);
                self.at += 1;
                inner
            }
            None | Some(Token::Close) => Math::Row(Vec::new()),
            _ => self
                .atom(tight, true)
                .unwrap_or_else(|| Math::Row(Vec::new())),
        }
    }

    fn words(&mut self) -> String {
        self.skip_spaces();
        let mut out = String::new();
        if self.peek() != Some(&Token::Open) {
            if let Some(Token::Char(c)) = self.next() {
                out.push(c);
            }
            return out;
        }
        self.at += 1;
        let mut open = 1;
        while let Some(token) = self.next() {
            match token {
                Token::Open => open += 1,
                Token::Close => {
                    open -= 1;
                    if open == 0 {
                        break;
                    }
                }
                Token::Space => out.push(' '),
                Token::Char(c) => out.push(c),
                Token::Raise => out.push('^'),
                Token::Lower => out.push('_'),
                Token::Cell => out.push('&'),
                Token::Line => out.push(' '),
                Token::Command(name) => out.push_str(
                    symbol(&name)
                        .or_else(|| relation(&name))
                        .unwrap_or(if name == " " || name == "," { " " } else { "" }),
                ),
            }
        }
        out
    }

    fn delimiter(&mut self) -> String {
        self.skip_spaces();
        match self.next() {
            Some(Token::Char('.')) | None => String::new(),
            Some(Token::Char(c)) => c.to_string(),
            Some(Token::Command(name)) => symbol(&name).unwrap_or("").to_owned(),
            _ => String::new(),
        }
    }

    fn grid(&mut self, name: &str) -> Math {
        if name.starts_with("array") || name.starts_with("alignedat") {
            self.words();
        }
        let mut rows = vec![Vec::new()];
        loop {
            let cell = self.row(Until::Cell, false);
            if let Some(row) = rows.last_mut() {
                row.push(cell);
            }
            match self.next() {
                Some(Token::Cell) => {}
                Some(Token::Line) => rows.push(Vec::new()),
                Some(Token::Command(end)) if end == "end" => {
                    self.words();
                    break;
                }
                None => break,
                _ => {}
            }
        }
        let empty = |cell: &Math| matches!(cell, Math::Row(inner) if inner.is_empty());
        rows.retain(|row| !row.iter().all(empty));
        let aligned = name.starts_with("align")
            || name.starts_with("split")
            || name.starts_with("gather")
            || name.starts_with("eq");
        let body = Box::new(Math::Grid { rows, aligned });
        let (open, close) = match name.trim_end_matches('*') {
            "pmatrix" => ("(", ")"),
            "bmatrix" => ("[", "]"),
            "Bmatrix" => ("{", "}"),
            "vmatrix" => ("|", "|"),
            "Vmatrix" => ("‖", "‖"),
            "cases" => ("{", ""),
            _ => return *body,
        };
        Math::Fenced(open.to_owned(), body, close.to_owned())
    }

    fn atom(&mut self, tight: bool, wants_operand: bool) -> Option<Math> {
        let spaced = |sign: &str| {
            Math::Text(if tight || wants_operand {
                sign.to_owned()
            } else {
                format!(" {sign} ")
            })
        };
        Some(match self.next()? {
            Token::Open => {
                let inner = self.row(Until::Close, tight);
                self.at += 1;
                inner
            }
            Token::Char(c) if c.is_alphabetic() => Math::Variable(c.to_string()),
            Token::Char(c) if c.is_ascii_digit() => {
                let mut number = c.to_string();
                while let Some(Token::Char(next)) = self.peek()
                    && (next.is_ascii_digit()
                        || (matches!(next, '.' | ',')
                            && matches!(self.tokens.get(self.at + 1), Some(Token::Char(after)) if after.is_ascii_digit())))
                {
                    number.push(*next);
                    self.at += 1;
                }
                Math::Text(number)
            }
            Token::Char('-') => spaced("−"),
            Token::Char('*') => spaced("∗"),
            Token::Char(c @ ('=' | '+' | '<' | '>')) => spaced(&c.to_string()),
            Token::Char('\'') => Math::Text("′".to_owned()),
            Token::Char(c @ (',' | ';')) => {
                Math::Text(format!("{c}{}", if tight { "" } else { " " }))
            }
            Token::Char(c) => Math::Text(c.to_string()),
            Token::Command(name) => return self.command(&name, tight, wants_operand),
            Token::Cell => Math::Text(" ".to_owned()),
            Token::Line => Math::Text(" ".to_owned()),
            Token::Close | Token::Raise | Token::Lower | Token::Space => return None,
        })
    }

    fn command(&mut self, name: &str, tight: bool, wants_operand: bool) -> Option<Math> {
        if let Some(text) = symbol(name) {
            let greek = text.chars().all(|c| ('α'..='ϕ').contains(&c));
            return Some(if greek {
                Math::Variable(text.to_owned())
            } else {
                Math::Text(text.to_owned())
            });
        }
        if let Some(text) = relation(name) {
            return Some(Math::Text(if tight || wants_operand {
                text.to_owned()
            } else {
                format!(" {text} ")
            }));
        }
        if let Some(text) = large(name) {
            return Some(Math::Text(text.to_owned()));
        }
        if function(name) {
            return Some(Math::Text(format!("{name}\u{2009}")));
        }
        if let Some(mark) = accent(name) {
            let mut inner = plain(&self.argument(true));
            if name == "underline" || inner.chars().count() > 1 && name != "overline" {
                return Some(Math::Variable(inner));
            }
            inner = inner.chars().flat_map(|c| [c, mark]).collect();
            return Some(Math::Variable(inner));
        }
        Some(match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let over = self.argument(tight);
                let under = self.argument(tight);
                Math::Fraction(Box::new(over), Box::new(under))
            }
            "binom" | "dbinom" | "tbinom" => {
                let over = self.argument(tight);
                let under = self.argument(tight);
                let rows = vec![vec![over], vec![under]];
                Math::Fenced(
                    "(".to_owned(),
                    Box::new(Math::Grid {
                        rows,
                        aligned: false,
                    }),
                    ")".to_owned(),
                )
            }
            "sqrt" => {
                self.skip_spaces();
                let index = (self.peek() == Some(&Token::Char('['))).then(|| {
                    self.at += 1;
                    let index = self.row(Until::Bracket, true);
                    self.at += 1;
                    Box::new(index)
                });
                Math::Root(index, Box::new(self.argument(tight)))
            }
            "left" => {
                let open = self.delimiter();
                let inner = self.row(Until::Right, tight);
                let close = if self.next().is_some() {
                    self.delimiter()
                } else {
                    String::new()
                };
                Math::Fenced(open, Box::new(inner), close)
            }
            "begin" => {
                let name = self.words();
                self.grid(&name)
            }
            "end" | "label" | "color" => {
                self.words();
                return None;
            }
            "boxed" | "fbox" => Math::Boxed(Box::new(self.argument(tight))),
            "text" | "textrm" | "mathrm" | "operatorname" | "textbf" | "mathbf" | "textit"
            | "mathsf" | "mathtt" | "mbox" | "hbox" | "mathit" | "mathcal" | "mathscr"
            | "boldsymbol" | "bm" | "mathfrak" => Math::Text(self.words()),
            "mathbb" => Math::Text(self.words().chars().map(blackboard).collect()),
            "tag" => Math::Text(format!("\u{2003}({})", self.words())),
            "pmod" => Math::Text(format!(" (mod {})", plain(&self.argument(true)))),
            "bmod" | "mod" => Math::Text(" mod ".to_owned()),
            "not" => Math::Text("\u{0338}".to_owned()),
            "quad" => Math::Text("\u{2003}".to_owned()),
            "qquad" => Math::Text("\u{2003}\u{2003}".to_owned()),
            "," | ":" | ";" | ">" | " " => Math::Text("\u{2009}".to_owned()),
            "!" | "right" | "displaystyle" | "textstyle" | "limits" | "nolimits" | "big"
            | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr"
            | "nonumber" | "notag" | "hline" => return None,
            other => Math::Text(other.to_owned()),
        })
    }
}

pub fn parse(source: &str) -> Math {
    let source = source.trim();
    let mut parser = Parser {
        tokens: tokens(source),
        at: 0,
        depth: 0,
    };
    if source.contains("\\\\") && !source.contains("\\begin") {
        return parser.grid("align");
    }
    parser.row(Until::End, false)
}

pub fn raised(c: char) -> Option<char> {
    let to = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻᵀ′∗*°";
    let from = "0123456789+-−=()abcdefghijklmnoprstuvwxyzT′∗*°";
    from.chars()
        .position(|known| known == c)
        .and_then(|at| to.chars().nth(at))
}

pub fn lowered(c: char) -> Option<char> {
    let from = "0123456789+-−=()aehijklmnoprstuvx";
    let to = "₀₁₂₃₄₅₆₇₈₉₊₋₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ";
    from.chars()
        .position(|known| known == c)
        .and_then(|at| to.chars().nth(at))
}

pub fn shifted(text: &str, shift: fn(char) -> Option<char>) -> Option<String> {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(shift)
        .collect()
}

fn script(inner: &Math, sign: char, shift: fn(char) -> Option<char>) -> String {
    let text = plain(inner);
    shifted(&text, shift).unwrap_or_else(|| {
        if text.chars().count() == 1 {
            format!("{sign}{text}")
        } else {
            format!("{sign}({text})")
        }
    })
}

fn grouped(inner: &Math) -> String {
    let text = plain(inner);
    let simple = text.chars().all(|c| c.is_alphanumeric() || c == '.')
        || matches!(
            inner,
            Math::Fenced(..) | Math::Scripts { .. } | Math::Root(..)
        );
    if simple { text } else { format!("({text})") }
}

pub fn pieces(math: &Math) -> Vec<(String, bool)> {
    match math {
        Math::Variable(text) => vec![(text.clone(), true)],
        Math::Row(inner) => inner.iter().flat_map(pieces).collect(),
        Math::Scripts {
            base, above, below, ..
        } => {
            let mut out = pieces(base);
            if let Some(below) = below {
                out.push((script(below, '_', lowered), false));
            }
            if let Some(above) = above {
                out.push((script(above, '^', raised), false));
            }
            if let Math::Text(text) = &**base
                && large_sign(text)
            {
                out.push((" ".to_owned(), false));
            }
            out
        }
        Math::Boxed(inner) => pieces(inner),
        Math::Fenced(open, inner, close) => {
            let mut out = vec![(open.clone(), false)];
            out.extend(pieces(inner));
            out.push((close.clone(), false));
            out
        }
        other => vec![(
            match other {
                Math::Text(text) => text.clone(),
                Math::Fraction(over, under) => format!("{}/{}", grouped(over), grouped(under)),
                Math::Root(index, inner) => {
                    let index = index
                        .as_deref()
                        .map(|index| script(index, '^', raised))
                        .unwrap_or_default();
                    format!("{index}√{}", grouped(inner))
                }
                Math::Grid { rows, .. } => rows
                    .iter()
                    .map(|row| row.iter().map(plain).collect::<Vec<_>>().join(" "))
                    .collect::<Vec<_>>()
                    .join("; "),
                _ => String::new(),
            },
            false,
        )],
    }
}

pub fn large_sign(text: &str) -> bool {
    matches!(text, "∑" | "∏" | "∐" | "⋃" | "⋂" | "∫" | "∬" | "∭" | "∮")
}

pub fn plain(math: &Math) -> String {
    pieces(math).into_iter().map(|(text, _)| text).collect()
}

pub fn lines_tall(math: &Math) -> f32 {
    match math {
        Math::Text(_) | Math::Variable(_) => 1.0,
        Math::Row(inner) => inner.iter().map(lines_tall).fold(1.0, f32::max),
        Math::Fraction(over, under) => lines_tall(over) + lines_tall(under),
        Math::Root(_, inner) | Math::Fenced(_, inner, _) => lines_tall(inner),
        Math::Boxed(inner) => lines_tall(inner) + 0.6,
        Math::Scripts {
            base,
            above,
            below,
            stacked,
        } => {
            let extra = [above, below].into_iter().flatten().count() as f32;
            lines_tall(base) + extra * if *stacked { 0.8 } else { 0.35 }
        }
        Math::Grid { rows, .. } => rows.iter().map(|row| row_tall(row)).sum(),
    }
}

pub fn row_tall(row: &[Math]) -> f32 {
    row.iter().map(lines_tall).fold(1.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(source: &str) -> String {
        plain(&parse(source))
    }

    #[test]
    fn formulas_read_well_in_a_line_of_text() {
        assert_eq!(shown("E = mc^2"), "E = mc²");
        assert_eq!(shown(r"x_1 + x_{n+1} \leq \pi"), "x₁ + xₙ₊₁ ≤ π");
        assert_eq!(shown(r"\frac{a+b}{2}"), "(a + b)/2");
        assert_eq!(shown(r"\sqrt{x} = \sqrt[3]{y+1}"), "√x = ³√(y + 1)");
        assert_eq!(shown("-b"), "−b");
        assert_eq!(shown(r"\mathbb{R}^n \to \mathbb{R}"), "ℝⁿ → ℝ");
        assert_eq!(shown(r"\left( \frac{1}{2} \right)^2"), "(1/2)²");
        assert_eq!(shown(r"\text{speed} = 3,000.5"), "speed = 3,000.5");
    }

    #[test]
    fn a_fraction_a_sum_and_lines_keep_their_shape() {
        assert!(matches!(parse(r"\frac{1}{2}"), Math::Fraction(..)));
        assert!(matches!(
            parse(r"\sum_{i=1}^{n}"),
            Math::Scripts {
                stacked: true,
                above: Some(_),
                below: Some(_),
                ..
            }
        ));
        let Math::Grid { rows, aligned } = parse(r"a &= b \\ &= c") else {
            panic!("lines")
        };
        assert!(aligned);
        assert_eq!(rows.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2]);
        let Math::Fenced(open, body, close) =
            parse(r"\begin{cases} x & x > 0 \\ 0 & y \end{cases}")
        else {
            panic!("cases")
        };
        assert_eq!((open.as_str(), close.as_str()), ("{", ""));
        assert_eq!(lines_tall(&body), 2.0);
    }

    #[test]
    fn half_written_or_odd_formulas_never_hang() {
        for source in [
            r"\frac{1",
            r"\left(",
            "^",
            "_{",
            r"\begin{matrix} a &",
            "}}}",
            r"\",
            "&&",
            r"\right)",
            r"\end{x}",
            r"\sqrt[",
            "]",
        ] {
            let _ = shown(source);
        }
        let _ = shown(&"{".repeat(5000));
        let _ = shown(&"x^{".repeat(5000));
        let _ = shown(&r"\left(".repeat(5000));
    }
}
