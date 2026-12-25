//! Àwòrán — Ayo's independent frontend language.
//!
//! `.ayoui` files are not Ayo source and do not become web documents.  They are
//! lexed, parsed and evaluated here, then projected onto the `Ui` model consumed
//! by the self-drawn browser.  The language has its own syntax, values,
//! functions, colour arithmetic and build-time validation.

use crate::gfx::Color;
use std::collections::{HashMap, HashSet};
use std::fs;

/// The default frontend, compiled into the single native binary.
pub const SOURCE: &str = include_str!("../示例/frontend.ayoui");

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Layout {
    Split,
    Tabs,
    Twin,
    Deck,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Decor {
    Dots,
    Grid,
    Bands,
    Rings,
    Rays,
    Arcs,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub panel: Color,
    pub panel_alt: Color,
    pub border: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub accent2: Color,
    pub ok: Color,
    pub err: Color,
    pub code_bg: Color,
    pub on_accent: Color,
    pub syntax_string: Color,
}

#[derive(Clone, Debug)]
pub struct Brand {
    pub language: String,
    pub native: String,
    pub tagline: String,
    pub scheme: String,
    pub monogram: String,
    pub shape: u8,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Execute,
    NextExample,
    ClearOutput,
    ShowHelp,
    BeginEdit,
    Quit,
    FinishEdit,
}

#[derive(Clone, Debug)]
pub struct CommandSpec {
    pub word: String,
    pub action: Action,
}

#[derive(Clone, Debug)]
pub struct Commands {
    pub run: CommandSpec,
    pub example: CommandSpec,
    pub clear: CommandSpec,
    pub help: CommandSpec,
    pub edit: CommandSpec,
    pub quit: CommandSpec,
    pub finish_edit: CommandSpec,
}

impl Commands {
    pub fn all(&self) -> [&CommandSpec; 7] {
        [
            &self.run,
            &self.example,
            &self.clear,
            &self.help,
            &self.edit,
            &self.quit,
            &self.finish_edit,
        ]
    }

    pub fn action_for(&self, word: &str) -> Option<Action> {
        let wanted = word.to_lowercase();
        self.all()
            .iter()
            .find(|spec| spec.word.to_lowercase() == wanted)
            .map(|spec| spec.action)
    }

    pub fn toolbar(&self) -> [&str; 5] {
        [
            self.run.word.as_str(),
            self.example.word.as_str(),
            self.clear.word.as_str(),
            self.help.word.as_str(),
            self.edit.word.as_str(),
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Labels {
    pub examples: String,
    pub builtins: String,
    pub syntax: String,
    pub source: String,
    pub output: String,
    pub lines: String,
}

#[derive(Clone, Debug)]
pub struct StatusWords {
    pub ready: String,
    pub ok: String,
    pub editing: String,
    pub saved: String,
    pub cleared: String,
    pub error: String,
    pub unknown: String,
}

#[derive(Clone, Debug)]
pub struct CopyWords {
    pub empty_output: String,
    pub empty_source: String,
    pub prompt: String,
    pub example_word: String,
    pub hint_idle: String,
    pub hint_edit: String,
}

#[derive(Clone, Debug)]
pub struct Cheat {
    pub call: String,
    pub meaning: String,
}

#[derive(Clone, Debug)]
pub struct Help {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Ui {
    pub title: String,
    pub brand: Brand,
    pub theme: Theme,
    pub layout: Layout,
    pub decor: Decor,
    pub commands: Commands,
    pub labels: Labels,
    pub status: StatusWords,
    pub copy: CopyWords,
    pub cheats: Vec<Cheat>,
    pub help: Help,
}

/// Load the embedded frontend, or parse a `.ayoui` file named on the CLI.
pub fn load(path: Option<&str>) -> Result<Ui, String> {
    match path {
        Some(path) => {
            let source = fs::read_to_string(path)
                .map_err(|e| format!("frontend: cannot read '{}': {}", path, e))?;
            Ui::parse(&source).map_err(|e| format!("frontend '{}': {}", path, e))
        }
        None => Ui::parse(SOURCE).map_err(|e| format!("embedded frontend: {}", e)),
    }
}

impl Ui {
    pub fn parse(source: &str) -> Result<Ui, String> {
        let program = Parser::parse(source)?;
        let value = Evaluator::new().run(&program.body)?;
        Ui::from_value(&program.title, &value)
    }

    fn from_value(title: &str, value: &Value) -> Result<Ui, String> {
        let root = as_map(value, "frontend")?;
        let brand_map = as_map(field(root, "brand", "frontend")?, "brand")?;
        let theme_map = as_map(field(root, "theme", "frontend")?, "theme")?;
        let commands_map = as_map(field(root, "commands", "frontend")?, "commands")?;
        let labels_map = as_map(field(root, "labels", "frontend")?, "labels")?;
        let status_map = as_map(field(root, "status", "frontend")?, "status")?;
        let copy_map = as_map(field(root, "copy", "frontend")?, "copy")?;
        let help_map = as_map(field(root, "help", "frontend")?, "help")?;

        let brand = Brand {
            language: string_field(brand_map, "language", "brand")?,
            native: string_field(brand_map, "native", "brand")?,
            tagline: string_field(brand_map, "tagline", "brand")?,
            scheme: string_field(brand_map, "scheme", "brand")?,
            monogram: string_field(brand_map, "monogram", "brand")?,
            shape: byte_field(brand_map, "shape", "brand")?,
        };
        if brand.shape > 4 {
            return Err("brand.shape: expected a brand mark number from 0 to 4".to_string());
        }

        let theme = Theme {
            bg_top: color_field(theme_map, "bg_top", "theme")?,
            bg_bottom: color_field(theme_map, "bg_bottom", "theme")?,
            panel: color_field(theme_map, "panel", "theme")?,
            panel_alt: color_field(theme_map, "panel_alt", "theme")?,
            border: color_field(theme_map, "border", "theme")?,
            text: color_field(theme_map, "text", "theme")?,
            dim: color_field(theme_map, "dim", "theme")?,
            accent: color_field(theme_map, "accent", "theme")?,
            accent2: color_field(theme_map, "accent2", "theme")?,
            ok: color_field(theme_map, "ok", "theme")?,
            err: color_field(theme_map, "err", "theme")?,
            code_bg: color_field(theme_map, "code_bg", "theme")?,
            on_accent: color_field(theme_map, "on_accent", "theme")?,
            syntax_string: color_field(theme_map, "syntax_string", "theme")?,
        };

        let layout = match string_field(root, "layout", "frontend")?.as_str() {
            "split" => Layout::Split,
            "tabs" => Layout::Tabs,
            "twin" => Layout::Twin,
            "deck" => Layout::Deck,
            other => return Err(format!("layout: unknown layout '{}'", other)),
        };
        let decor = match string_field(root, "decor", "frontend")?.as_str() {
            "dots" => Decor::Dots,
            "grid" => Decor::Grid,
            "bands" => Decor::Bands,
            "rings" => Decor::Rings,
            "rays" => Decor::Rays,
            "arcs" => Decor::Arcs,
            other => return Err(format!("decor: unknown decoration '{}'", other)),
        };

        let commands = Commands {
            run: command_field(commands_map, "run")?,
            example: command_field(commands_map, "example")?,
            clear: command_field(commands_map, "clear")?,
            help: command_field(commands_map, "help")?,
            edit: command_field(commands_map, "edit")?,
            quit: command_field(commands_map, "quit")?,
            finish_edit: command_field(commands_map, "finish_edit")?,
        };
        let mut seen_actions = HashSet::new();
        let mut seen_words = HashSet::new();
        for spec in commands.all() {
            if spec.word.trim().is_empty() || spec.word.chars().any(char::is_whitespace) {
                return Err("commands.*.word: expected one non-blank command word".to_string());
            }
            if !seen_actions.insert(spec.action) {
                return Err("commands.*.action: every command needs a different action".to_string());
            }
            if !seen_words.insert(spec.word.to_lowercase()) {
                return Err(format!("commands.*.word: duplicate command '{}'", spec.word));
            }
        }

        let labels = Labels {
            examples: string_field(labels_map, "examples", "labels")?,
            builtins: string_field(labels_map, "builtins", "labels")?,
            syntax: string_field(labels_map, "syntax", "labels")?,
            source: string_field(labels_map, "source", "labels")?,
            output: string_field(labels_map, "output", "labels")?,
            lines: string_field(labels_map, "lines", "labels")?,
        };
        let status = StatusWords {
            ready: string_field(status_map, "ready", "status")?,
            ok: string_field(status_map, "ok", "status")?,
            editing: string_field(status_map, "editing", "status")?,
            saved: string_field(status_map, "saved", "status")?,
            cleared: string_field(status_map, "cleared", "status")?,
            error: string_field(status_map, "error", "status")?,
            unknown: string_field(status_map, "unknown", "status")?,
        };
        let copy = CopyWords {
            empty_output: string_field(copy_map, "empty_output", "copy")?,
            empty_source: string_field(copy_map, "empty_source", "copy")?,
            prompt: string_field(copy_map, "prompt", "copy")?,
            example_word: string_field(copy_map, "example_word", "copy")?,
            hint_idle: string_field(copy_map, "hint_idle", "copy")?,
            hint_edit: string_field(copy_map, "hint_edit", "copy")?,
        };

        let cheat_values = as_list(field(root, "cheats", "frontend")?, "cheats")?;
        let mut cheats = Vec::new();
        for (i, item) in cheat_values.iter().enumerate() {
            let path = format!("cheats[{}]", i);
            let pair = as_list(item, &path)?;
            if pair.len() != 2 {
                return Err(format!("{}: expected [call, meaning]", path));
            }
            cheats.push(Cheat {
                call: as_string(&pair[0], &format!("{}[0]", path))?,
                meaning: as_string(&pair[1], &format!("{}[1]", path))?,
            });
        }

        let help_title = string_field(help_map, "title", "help")?;
        let help_lines_value = field(help_map, "lines", "help")?;
        let help_lines_raw = as_list(help_lines_value, "help.lines")?;
        let mut help_lines = Vec::new();
        for (i, item) in help_lines_raw.iter().enumerate() {
            help_lines.push(as_string(item, &format!("help.lines[{}]", i))?);
        }

        Ok(Ui {
            title: title.to_string(),
            brand,
            theme,
            layout,
            decor,
            commands,
            labels,
            status,
            copy,
            cheats,
            help: Help {
                title: help_title,
                lines: help_lines,
            },
        })
    }
}

fn command_field(
    map: &[(String, Value)],
    name: &str,
) -> Result<CommandSpec, String> {
    let path = format!("commands.{}", name);
    let spec = as_map(field(map, name, "commands")?, &path)?;
    let word = string_field(spec, "word", &path)?;
    let action = string_field(spec, "action", &path)?;
    let action = match action.as_str() {
        "execute" => Action::Execute,
        "next_example" => Action::NextExample,
        "clear_output" => Action::ClearOutput,
        "show_help" => Action::ShowHelp,
        "begin_edit" => Action::BeginEdit,
        "quit" => Action::Quit,
        "finish_edit" => Action::FinishEdit,
        other => {
            return Err(format!(
                "{}.action: unknown action '{}'",
                path, other
            ))
        }
    };
    Ok(CommandSpec { word, action })
}

fn as_map<'a>(value: &'a Value, path: &str) -> Result<&'a [(String, Value)], String> {
    match value {
        Value::Map(map) => Ok(map),
        other => Err(format!(
            "{}: expected a map, found {}",
            path,
            other.type_name()
        )),
    }
}

fn as_list<'a>(value: &'a Value, path: &str) -> Result<&'a [Value], String> {
    match value {
        Value::List(items) => Ok(items),
        other => Err(format!(
            "{}: expected a list, found {}",
            path,
            other.type_name()
        )),
    }
}

fn as_string(value: &Value, path: &str) -> Result<String, String> {
    match value {
        Value::Str(s) => Ok(s.clone()),
        other => Err(format!(
            "{}: expected text, found {}",
            path,
            other.type_name()
        )),
    }
}

fn field<'a>(
    map: &'a [(String, Value)],
    name: &str,
    path: &str,
) -> Result<&'a Value, String> {
    map.iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
        .ok_or_else(|| format!("{}.{}: required field is missing", path, name))
}

fn string_field(map: &[(String, Value)], name: &str, path: &str) -> Result<String, String> {
    as_string(field(map, name, path)?, &format!("{}.{}", path, name))
}

fn color_field(map: &[(String, Value)], name: &str, path: &str) -> Result<Color, String> {
    let value = field(map, name, path)?;
    match value {
        Value::Color(c) => Ok(*c),
        other => Err(format!(
            "{}.{}: expected a colour (use rgb or rgba), found {}",
            path,
            name,
            other.type_name()
        )),
    }
}

fn byte_field(map: &[(String, Value)], name: &str, path: &str) -> Result<u8, String> {
    let value = field(map, name, path)?;
    let n = match value {
        Value::Num(n) => *n,
        other => {
            return Err(format!(
                "{}.{}: expected a number, found {}",
                path,
                name,
                other.type_name()
            ))
        }
    };
    if n.fract() != 0.0 || n < 0.0 || n > 255.0 {
        return Err(format!(
            "{}.{}: expected a whole number from 0 to 255",
            path, name
        ));
    }
    Ok(n as u8)
}

// ---------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Color(Color),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}

impl Value {
    fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "nothing",
            Value::Bool(_) => "a boolean",
            Value::Num(_) => "a number",
            Value::Str(_) => "text",
            Value::Color(_) => "a colour",
            Value::List(_) => "a list",
            Value::Map(_) => "a map",
        }
    }
}

// ---------------------------------------------------------------------------
// Lexer
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum TokenKind {
    Ident(String),
    Number(f64),
    Str(String),
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semicolon,
    Dot,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    NotEq,
    Lt,
    Lte,
    Gt,
    Gte,
    AndAnd,
    OrOr,
    Bang,
    Let,
    Fn,
    Return,
    If,
    Else,
    True,
    False,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    line: usize,
    col: usize,
}

struct Lexer {
    chars: Vec<char>,
    i: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    fn new(source: &str) -> Lexer {
        Lexer {
            chars: source.chars().collect(),
            i: 0,
            line: 1,
            col: 1,
        }
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.i + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn error<T>(&self, line: usize, col: usize, msg: impl Into<String>) -> Result<T, String> {
        Err(format!(
            "lex error [line {}, column {}]: {}",
            line,
            col,
            msg.into()
        ))
    }

    fn tokenize(mut self) -> Result<Vec<Token>, String> {
        let mut out = Vec::new();
        while let Some(c) = self.peek(0) {
            if c == '\n' || c == '\r' || c == ' ' || c == '\t' {
                self.bump();
                continue;
            }
            if c == '#' {
                while let Some(ch) = self.peek(0) {
                    if ch == '\n' {
                        break;
                    }
                    self.bump();
                }
                continue;
            }
            if c == '/' && self.peek(1) == Some('/') {
                while let Some(ch) = self.peek(0) {
                    if ch == '\n' {
                        break;
                    }
                    self.bump();
                }
                continue;
            }
            let line = self.line;
            let col = self.col;
            let kind = if c == '"' {
                self.lex_string(line, col)?
            } else if c.is_ascii_digit() {
                self.lex_number()
            } else if is_ident_start(c) {
                self.lex_ident()
            } else {
                self.bump();
                match c {
                    '{' => TokenKind::LBrace,
                    '}' => TokenKind::RBrace,
                    '(' => TokenKind::LParen,
                    ')' => TokenKind::RParen,
                    '[' => TokenKind::LBracket,
                    ']' => TokenKind::RBracket,
                    ',' => TokenKind::Comma,
                    ':' => TokenKind::Colon,
                    ';' => TokenKind::Semicolon,
                    '.' => TokenKind::Dot,
                    '+' => TokenKind::Plus,
                    '-' => TokenKind::Minus,
                    '*' => TokenKind::Star,
                    '%' => TokenKind::Percent,
                    '=' => {
                        if self.peek(0) == Some('=') {
                            self.bump();
                            TokenKind::EqEq
                        } else {
                            TokenKind::Assign
                        }
                    }
                    '!' => {
                        if self.peek(0) == Some('=') {
                            self.bump();
                            TokenKind::NotEq
                        } else {
                            TokenKind::Bang
                        }
                    }
                    '<' => {
                        if self.peek(0) == Some('=') {
                            self.bump();
                            TokenKind::Lte
                        } else {
                            TokenKind::Lt
                        }
                    }
                    '>' => {
                        if self.peek(0) == Some('=') {
                            self.bump();
                            TokenKind::Gte
                        } else {
                            TokenKind::Gt
                        }
                    }
                    '&' => {
                        if self.peek(0) == Some('&') {
                            self.bump();
                            TokenKind::AndAnd
                        } else {
                            return self.error(line, col, "expected '&' after '&'");
                        }
                    }
                    '|' => {
                        if self.peek(0) == Some('|') {
                            self.bump();
                            TokenKind::OrOr
                        } else {
                            return self.error(line, col, "expected '|' after '|'");
                        }
                    }
                    '/' => TokenKind::Slash,
                    other => {
                        return self.error(
                            line,
                            col,
                            format!("unexpected character '{}'", other),
                        )
                    }
                }
            };
            out.push(Token { kind, line, col });
        }
        out.push(Token {
            kind: TokenKind::Eof,
            line: self.line,
            col: self.col,
        });
        Ok(out)
    }

    fn lex_ident(&mut self) -> TokenKind {
        let mut s = String::new();
        while let Some(c) = self.peek(0) {
            if is_ident_continue(c) {
                s.push(c);
                self.bump();
            } else {
                break;
            }
        }
        match s.as_str() {
            "let" => TokenKind::Let,
            "fn" => TokenKind::Fn,
            "return" => TokenKind::Return,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            _ => TokenKind::Ident(s),
        }
    }

    fn lex_number(&mut self) -> TokenKind {
        let mut s = String::new();
        while let Some(c) = self.peek(0) {
            if c.is_ascii_digit() {
                s.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if self.peek(0) == Some('.') {
            if matches!(self.peek(1), Some(c) if c.is_ascii_digit()) {
                s.push('.');
                self.bump();
                while let Some(c) = self.peek(0) {
                    if c.is_ascii_digit() {
                        s.push(c);
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
        }
        TokenKind::Number(s.parse::<f64>().unwrap_or(f64::NAN))
    }

    fn lex_string(&mut self, line: usize, col: usize) -> Result<TokenKind, String> {
        self.bump(); // opening quote
        let mut s = String::new();
        loop {
            let c = match self.bump() {
                Some(c) => c,
                None => return self.error(line, col, "unterminated text literal"),
            };
            if c == '"' {
                return Ok(TokenKind::Str(s));
            }
            if c != '\\' {
                s.push(c);
                continue;
            }
            let escaped = match self.bump() {
                Some(c) => c,
                None => return self.error(line, col, "unterminated text escape"),
            };
            match escaped {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                '"' => s.push('"'),
                '\\' => s.push('\\'),
                'u' => {
                    let escaped_char = self.lex_unicode_escape(line, col)?;
                    s.push(escaped_char);
                }
                other => {
                    return self.error(
                        line,
                        col,
                        format!("unknown escape '\\{}'", other),
                    )
                }
            }
        }
    }

    fn lex_unicode_escape(&mut self, line: usize, col: usize) -> Result<char, String> {
        let hex = if self.peek(0) == Some('{') {
            self.bump();
            let mut digits = String::new();
            loop {
                match self.bump() {
                    Some('}') => break,
                    Some(c) if c.is_ascii_hexdigit() => digits.push(c),
                    _ => return self.error(line, col, "invalid \\u{...} escape"),
                }
            }
            digits
        } else {
            let mut digits = String::new();
            for _ in 0..4 {
                match self.bump() {
                    Some(c) if c.is_ascii_hexdigit() => digits.push(c),
                    _ => return self.error(line, col, "expected four hex digits after \\u"),
                }
            }
            digits
        };
        let code = u32::from_str_radix(&hex, 16)
            .map_err(|_| format!("lex error [line {}, column {}]: bad unicode escape", line, col))?;
        char::from_u32(code)
            .ok_or_else(|| format!("lex error [line {}, column {}]: invalid unicode scalar", line, col))
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || ('\u{0300}'..='\u{036F}').contains(&c)
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || ('\u{0300}'..='\u{036F}').contains(&c)
}

// ---------------------------------------------------------------------------
// AST and parser
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Program {
    title: String,
    body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
struct Stmt {
    kind: StmtKind,
    line: usize,
}

#[derive(Clone, Debug)]
enum StmtKind {
    Let(String, Expr),
    Assign(String, Expr),
    Function(String, Vec<String>, Vec<Stmt>),
    Return(Option<Expr>),
    Expr(Expr),
}

#[derive(Clone, Debug)]
struct Expr {
    kind: ExprKind,
    line: usize,
}

#[derive(Clone, Debug)]
enum ExprKind {
    Num(f64),
    Str(String),
    Bool(bool),
    Var(String),
    List(Vec<Expr>),
    Map(Vec<(String, Expr)>),
    Call(String, Vec<Expr>),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Copy, Clone, Debug)]
enum UnaryOp {
    Neg,
    Not,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn parse(source: &str) -> Result<Program, String> {
        let tokens = Lexer::new(source).tokenize()?;
        Parser { tokens, pos: 0 }.program()
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn err<T>(&self, msg: impl Into<String>) -> Result<T, String> {
        let t = self.peek();
        Err(format!(
            "parse error [line {}, column {}]: {}",
            t.line,
            t.col,
            msg.into()
        ))
    }

    fn expect(&mut self, kind: &TokenKind, what: &str) -> Result<Token, String> {
        if self.peek_kind() == kind {
            Ok(self.bump())
        } else {
            self.err(format!("expected {}", what))
        }
    }

    fn identifier(&mut self, what: &str) -> Result<String, String> {
        match self.peek_kind().clone() {
            TokenKind::Ident(name) => {
                self.bump();
                Ok(name)
            }
            _ => self.err(format!("expected {}", what)),
        }
    }

    fn program(mut self) -> Result<Program, String> {
        let root = match self.peek_kind().clone() {
            TokenKind::Ident(name) if name == "àwòrán" || name == "aworan" => {
                self.bump();
                name
            }
            _ => return self.err("a frontend must start with 'àwòrán \"title\" {'"),
        };
        let _ = root;
        let title = match self.bump().kind {
            TokenKind::Str(s) => s,
            _ => return self.err("expected the frontend title as text after àwòrán"),
        };
        self.expect(&TokenKind::LBrace, "'{'")?;
        let body = self.statements(true)?;
        self.expect(&TokenKind::RBrace, "'}'")?;
        if *self.peek_kind() != TokenKind::Eof {
            return self.err("unexpected text after the frontend block");
        }
        Ok(Program { title, body })
    }

    fn statements(&mut self, top_level: bool) -> Result<Vec<Stmt>, String> {
        let mut out = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            if *self.peek_kind() == TokenKind::Semicolon {
                self.bump();
                continue;
            }
            let line = self.peek().line;
            let kind = match self.peek_kind().clone() {
                TokenKind::Let => {
                    self.bump();
                    let name = self.identifier("a name after let")?;
                    self.expect(&TokenKind::Assign, "'='")?;
                    let expr = self.expression()?;
                    self.eat_semicolon();
                    StmtKind::Let(name, expr)
                }
                TokenKind::Fn => {
                    self.bump();
                    let name = self.identifier("a function name")?;
                    let params = self.parameters()?;
                    self.expect(&TokenKind::LBrace, "'{' after function parameters")?;
                    let body = self.statements(false)?;
                    self.expect(&TokenKind::RBrace, "'}' to close the function")?;
                    StmtKind::Function(name, params, body)
                }
                TokenKind::Return => {
                    self.bump();
                    let value = if matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Semicolon)
                    {
                        None
                    } else {
                        Some(self.expression()?)
                    };
                    self.eat_semicolon();
                    StmtKind::Return(value)
                }
                TokenKind::Ident(name) if self.peek_next_kind() == &TokenKind::Assign => {
                    if !top_level {
                        return self.err(
                            "only the frontend root may assign interface fields; use let locally",
                        );
                    }
                    self.bump();
                    self.bump();
                    let expr = self.expression()?;
                    self.eat_semicolon();
                    StmtKind::Assign(name, expr)
                }
                _ => {
                    let expr = self.expression()?;
                    self.eat_semicolon();
                    StmtKind::Expr(expr)
                }
            };
            out.push(Stmt { kind, line });
        }
        Ok(out)
    }

    fn eat_semicolon(&mut self) {
        if *self.peek_kind() == TokenKind::Semicolon {
            self.bump();
        }
    }

    fn parameters(&mut self) -> Result<Vec<String>, String> {
        self.expect(&TokenKind::LParen, "'(' after function name")?;
        let mut out = Vec::new();
        if *self.peek_kind() == TokenKind::RParen {
            self.bump();
            return Ok(out);
        }
        loop {
            out.push(self.identifier("a parameter name")?);
            if *self.peek_kind() == TokenKind::Comma {
                self.bump();
                continue;
            }
            break;
        }
        self.expect(&TokenKind::RParen, "')' after parameters")?;
        Ok(out)
    }

    fn peek_next_kind(&self) -> &TokenKind {
        let idx = (self.pos + 1).min(self.tokens.len() - 1);
        &self.tokens[idx].kind
    }

    fn expression(&mut self) -> Result<Expr, String> {
        self.or_expr()
    }

    fn or_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.and_expr()?;
        while *self.peek_kind() == TokenKind::OrOr {
            let line = self.bump().line;
            let right = self.and_expr()?;
            left = Expr {
                kind: ExprKind::Binary(BinaryOp::Or, Box::new(left), Box::new(right)),
                line,
            };
        }
        Ok(left)
    }

    fn and_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.equality_expr()?;
        while *self.peek_kind() == TokenKind::AndAnd {
            let line = self.bump().line;
            let right = self.equality_expr()?;
            left = Expr {
                kind: ExprKind::Binary(BinaryOp::And, Box::new(left), Box::new(right)),
                line,
            };
        }
        Ok(left)
    }

    fn equality_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.comparison_expr()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::EqEq => BinaryOp::Eq,
                TokenKind::NotEq => BinaryOp::Ne,
                _ => break,
            };
            let line = self.bump().line;
            let right = self.comparison_expr()?;
            left = Expr {
                kind: ExprKind::Binary(op, Box::new(left), Box::new(right)),
                line,
            };
        }
        Ok(left)
    }

    fn comparison_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.additive_expr()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::Lte => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::Gte => BinaryOp::Ge,
                _ => break,
            };
            let line = self.bump().line;
            let right = self.additive_expr()?;
            left = Expr {
                kind: ExprKind::Binary(op, Box::new(left), Box::new(right)),
                line,
            };
        }
        Ok(left)
    }

    fn additive_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.multiplicative_expr()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            let line = self.bump().line;
            let right = self.multiplicative_expr()?;
            left = Expr {
                kind: ExprKind::Binary(op, Box::new(left), Box::new(right)),
                line,
            };
        }
        Ok(left)
    }

    fn multiplicative_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.unary_expr()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                _ => break,
            };
            let line = self.bump().line;
            let right = self.unary_expr()?;
            left = Expr {
                kind: ExprKind::Binary(op, Box::new(left), Box::new(right)),
                line,
            };
        }
        Ok(left)
    }

    fn unary_expr(&mut self) -> Result<Expr, String> {
        match self.peek_kind() {
            TokenKind::Minus => {
                let line = self.bump().line;
                let expr = self.unary_expr()?;
                Ok(Expr {
                    kind: ExprKind::Unary(UnaryOp::Neg, Box::new(expr)),
                    line,
                })
            }
            TokenKind::Bang => {
                let line = self.bump().line;
                let expr = self.unary_expr()?;
                Ok(Expr {
                    kind: ExprKind::Unary(UnaryOp::Not, Box::new(expr)),
                    line,
                })
            }
            _ => self.postfix_expr(),
        }
    }

    fn postfix_expr(&mut self) -> Result<Expr, String> {
        let mut expr = self.primary_expr()?;
        loop {
            if *self.peek_kind() == TokenKind::Dot {
                self.bump();
                let name = self.identifier("a field name after '.'")?;
                let line = expr.line;
                expr = Expr {
                    kind: ExprKind::Field(Box::new(expr), name),
                    line,
                };
            } else if *self.peek_kind() == TokenKind::LBracket {
                let line = self.bump().line;
                let index = self.expression()?;
                self.expect(&TokenKind::RBracket, "']' after index")?;
                expr = Expr {
                    kind: ExprKind::Index(Box::new(expr), Box::new(index)),
                    line,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn primary_expr(&mut self) -> Result<Expr, String> {
        let token = self.bump();
        let line = token.line;
        match token.kind {
            TokenKind::Number(n) => Ok(Expr {
                kind: ExprKind::Num(n),
                line,
            }),
            TokenKind::Str(s) => Ok(Expr {
                kind: ExprKind::Str(s),
                line,
            }),
            TokenKind::True => Ok(Expr {
                kind: ExprKind::Bool(true),
                line,
            }),
            TokenKind::False => Ok(Expr {
                kind: ExprKind::Bool(false),
                line,
            }),
            TokenKind::Ident(name) => {
                if *self.peek_kind() == TokenKind::LParen {
                    self.bump();
                    let mut args = Vec::new();
                    if *self.peek_kind() != TokenKind::RParen {
                        loop {
                            args.push(self.expression()?);
                            if *self.peek_kind() == TokenKind::Comma {
                                self.bump();
                                continue;
                            }
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "')' after arguments")?;
                    Ok(Expr {
                        kind: ExprKind::Call(name, args),
                        line,
                    })
                } else {
                    Ok(Expr {
                        kind: ExprKind::Var(name),
                        line,
                    })
                }
            }
            TokenKind::LParen => {
                let expr = self.expression()?;
                self.expect(&TokenKind::RParen, "')'")?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                let mut items = Vec::new();
                if *self.peek_kind() != TokenKind::RBracket {
                    loop {
                        items.push(self.expression()?);
                        if *self.peek_kind() == TokenKind::Comma {
                            self.bump();
                            if *self.peek_kind() == TokenKind::RBracket {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect(&TokenKind::RBracket, "']' after list")?;
                Ok(Expr {
                    kind: ExprKind::List(items),
                    line,
                })
            }
            TokenKind::LBrace => {
                let mut items: Vec<(String, Expr)> = Vec::new();
                if *self.peek_kind() != TokenKind::RBrace {
                    loop {
                        let key = match self.peek_kind().clone() {
                            TokenKind::Ident(name) => {
                                self.bump();
                                name
                            }
                            TokenKind::Str(name) => {
                                self.bump();
                                name
                            }
                            _ => return self.err("expected a map key"),
                        };
                        if items.iter().any(|(existing, _)| existing == &key) {
                            return self.err(format!("duplicate map key '{}'", key));
                        }
                        self.expect(&TokenKind::Colon, "':' after map key")?;
                        let value = self.expression()?;
                        items.push((key, value));
                        if *self.peek_kind() == TokenKind::Comma {
                            self.bump();
                            if *self.peek_kind() == TokenKind::RBrace {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect(&TokenKind::RBrace, "'}' after map")?;
                Ok(Expr {
                    kind: ExprKind::Map(items),
                    line,
                })
            }
            TokenKind::If => {
                let cond = self.expression()?;
                self.expect(&TokenKind::LBrace, "'{' after if condition")?;
                let yes = self.expression()?;
                self.expect(&TokenKind::RBrace, "'}' after the true branch")?;
                self.expect(&TokenKind::Else, "'else'")?;
                self.expect(&TokenKind::LBrace, "'{' after else")?;
                let no = self.expression()?;
                self.expect(&TokenKind::RBrace, "'}' after the false branch")?;
                Ok(Expr {
                    kind: ExprKind::Conditional(
                        Box::new(cond),
                        Box::new(yes),
                        Box::new(no),
                    ),
                    line,
                })
            }
            other => {
                self.pos -= 1;
                self.err(format!("unexpected token in expression: {:?}", other))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Evaluator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Function {
    params: Vec<String>,
    body: Vec<Stmt>,
}

enum Flow {
    Continue,
    Return(Value),
}

struct Evaluator {
    globals: HashMap<String, Value>,
    functions: HashMap<String, Function>,
    frames: Vec<HashMap<String, Value>>,
    assigned: Vec<(String, Value)>,
    depth: usize,
}

impl Evaluator {
    fn new() -> Evaluator {
        Evaluator {
            globals: HashMap::new(),
            functions: HashMap::new(),
            frames: Vec::new(),
            assigned: Vec::new(),
            depth: 0,
        }
    }

    fn run(mut self, body: &[Stmt]) -> Result<Value, String> {
        // Function declarations are visible throughout the frontend, even before
        // their textual definition.  This is useful for derived colours and text.
        for stmt in body {
            if let StmtKind::Function(name, params, fn_body) = &stmt.kind {
                self.functions.insert(
                    name.clone(),
                    Function {
                        params: params.clone(),
                        body: fn_body.clone(),
                    },
                );
            }
        }
        match self.exec_block(body, true)? {
            Flow::Return(_) => Err(format!("line: return outside a function")),
            Flow::Continue => Ok(Value::Map(self.assigned)),
        }
    }

    fn exec_block(&mut self, body: &[Stmt], top_level: bool) -> Result<Flow, String> {
        for stmt in body {
            match &stmt.kind {
                StmtKind::Let(name, expr) => {
                    let value = self.eval(expr)?;
                    if let Some(frame) = self.frames.last_mut() {
                        frame.insert(name.clone(), value);
                    } else {
                        self.globals.insert(name.clone(), value);
                    }
                }
                StmtKind::Assign(name, expr) => {
                    if !top_level {
                        return Err(format!(
                            "line {}: assignment is only allowed at the frontend root",
                            stmt.line
                        ));
                    }
                    let value = self.eval(expr)?;
                    self.globals.insert(name.clone(), value.clone());
                    if let Some(existing) = self.assigned.iter_mut().find(|(k, _)| k == name) {
                        existing.1 = value;
                    } else {
                        self.assigned.push((name.clone(), value));
                    }
                }
                StmtKind::Function(name, params, fn_body) => {
                    if !top_level {
                        return Err(format!(
                            "line {}: functions may only be declared at the frontend root",
                            stmt.line
                        ));
                    }
                    // Already registered in run(); keep this for clarity when
                    // called directly from tests or future evaluators.
                    if !self.functions.contains_key(name) {
                        self.functions.insert(
                            name.clone(),
                            Function {
                                params: params.clone(),
                                body: fn_body.clone(),
                            },
                        );
                    }
                }
                StmtKind::Return(expr) => {
                    if top_level {
                        return Err(format!(
                            "line {}: return outside a function",
                            stmt.line
                        ));
                    }
                    let value = match expr {
                        Some(e) => self.eval(e)?,
                        None => Value::Null,
                    };
                    return Ok(Flow::Return(value));
                }
                StmtKind::Expr(expr) => {
                    let _ = self.eval(expr)?;
                }
            }
        }
        Ok(Flow::Continue)
    }

    fn lookup(&self, name: &str) -> Option<&Value> {
        for frame in self.frames.iter().rev() {
            if let Some(v) = frame.get(name) {
                return Some(v);
            }
        }
        self.globals.get(name)
    }

    fn eval(&mut self, expr: &Expr) -> Result<Value, String> {
        self.depth += 1;
        if self.depth > 128 {
            self.depth -= 1;
            return Err("evaluation depth exceeded 128 calls".to_string());
        }
        let result = self.eval_inner(expr);
        self.depth -= 1;
        result.map_err(|msg| {
            if msg.starts_with("line ") {
                msg
            } else {
                format!("line {}: {}", expr.line, msg)
            }
        })
    }

    fn eval_inner(&mut self, expr: &Expr) -> Result<Value, String> {
        match &expr.kind {
            ExprKind::Num(n) => Ok(Value::Num(*n)),
            ExprKind::Str(s) => Ok(Value::Str(s.clone())),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Var(name) => self
                .lookup(name)
                .cloned()
                .ok_or_else(|| format!("unknown name '{}'", name)),
            ExprKind::List(items) => {
                let mut values = Vec::new();
                for item in items {
                    values.push(self.eval(item)?);
                }
                Ok(Value::List(values))
            }
            ExprKind::Map(items) => {
                let mut values = Vec::new();
                for (key, item) in items {
                    values.push((key.clone(), self.eval(item)?));
                }
                Ok(Value::Map(values))
            }
            ExprKind::Call(name, args) => {
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.eval(arg)?);
                }
                self.call(name, values)
            }
            ExprKind::Unary(op, inner) => {
                let value = self.eval(inner)?;
                match op {
                    UnaryOp::Neg => match value {
                        Value::Num(n) => Ok(Value::Num(-n)),
                        other => Err(format!("numeric negation needs a number, found {}", other.type_name())),
                    },
                    UnaryOp::Not => match value {
                        Value::Bool(b) => Ok(Value::Bool(!b)),
                        other => Err(format!("'!' needs a boolean, found {}", other.type_name())),
                    },
                }
            }
            ExprKind::Binary(op, left, right) => self.binary(*op, left, right),
            ExprKind::Field(base, name) => {
                let value = self.eval(base)?;
                match value {
                    Value::Map(map) => map
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, value)| value.clone())
                        .ok_or_else(|| format!("map has no field '{}'", name)),
                    other => Err(format!(
                        "field '{}' needs a map, found {}",
                        name,
                        other.type_name()
                    )),
                }
            }
            ExprKind::Index(base, index) => {
                let container = self.eval(base)?;
                let key = self.eval(index)?;
                match (container, key) {
                    (Value::List(items), Value::Num(n)) => {
                        if n.fract() != 0.0 || n < 0.0 || n as usize >= items.len() {
                            return Err("list index is out of range".to_string());
                        }
                        Ok(items[n as usize].clone())
                    }
                    (Value::Map(map), Value::Str(key)) => map
                        .iter()
                        .find(|(name, _)| name == &key)
                        .map(|(_, value)| value.clone())
                        .ok_or_else(|| format!("map has no field '{}'", key)),
                    (other, _) => Err(format!(
                        "indexing needs a list with a number or a map with text, found {}",
                        other.type_name()
                    )),
                }
            }
            ExprKind::Conditional(cond, yes, no) => match self.eval(cond)? {
                Value::Bool(true) => self.eval(yes),
                Value::Bool(false) => self.eval(no),
                other => Err(format!(
                    "if condition needs a boolean, found {}",
                    other.type_name()
                )),
            },
        }
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr) -> Result<Value, String> {
        if op == BinaryOp::Or {
            let l = self.eval(left)?;
            return match l {
                Value::Bool(true) => Ok(Value::Bool(true)),
                Value::Bool(false) => match self.eval(right)? {
                    Value::Bool(b) => Ok(Value::Bool(b)),
                    other => Err(format!("'||' needs booleans, found {}", other.type_name())),
                },
                other => Err(format!("'||' needs booleans, found {}", other.type_name())),
            };
        }
        if op == BinaryOp::And {
            let l = self.eval(left)?;
            return match l {
                Value::Bool(false) => Ok(Value::Bool(false)),
                Value::Bool(true) => match self.eval(right)? {
                    Value::Bool(b) => Ok(Value::Bool(b)),
                    other => Err(format!("'&&' needs booleans, found {}", other.type_name())),
                },
                other => Err(format!("'&&' needs booleans, found {}", other.type_name())),
            };
        }
        let a = self.eval(left)?;
        let b = self.eval(right)?;
        match op {
            BinaryOp::Eq => Ok(Value::Bool(a == b)),
            BinaryOp::Ne => Ok(Value::Bool(a != b)),
            BinaryOp::Add => match (a, b) {
                (Value::Str(a), Value::Str(b)) => Ok(Value::Str(a + &b)),
                (Value::Num(a), Value::Num(b)) => Ok(Value::Num(a + b)),
                (a, b) => Err(format!(
                    "'+' needs two numbers or two texts, found {} and {}",
                    a.type_name(),
                    b.type_name()
                )),
            },
            BinaryOp::Sub => numeric(a, b, op, |a, b| a - b),
            BinaryOp::Mul => numeric(a, b, op, |a, b| a * b),
            BinaryOp::Div => {
                if let Value::Num(0.0) = b {
                    return Err("division by zero".to_string());
                }
                numeric(a, b, op, |a, b| a / b)
            }
            BinaryOp::Mod => {
                if let Value::Num(0.0) = b {
                    return Err("division by zero".to_string());
                }
                numeric(a, b, op, |a, b| a % b)
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => match (a, b) {
                (Value::Num(a), Value::Num(b)) => Ok(Value::Bool(match op {
                    BinaryOp::Lt => a < b,
                    BinaryOp::Le => a <= b,
                    BinaryOp::Gt => a > b,
                    BinaryOp::Ge => a >= b,
                    _ => unreachable!(),
                })),
                (a, b) => Err(format!(
                    "comparison needs two numbers, found {} and {}",
                    a.type_name(),
                    b.type_name()
                )),
            },
            BinaryOp::Or | BinaryOp::And => unreachable!(),
        }
    }

    fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        if let Some(function) = self.functions.get(name).cloned() {
            if args.len() != function.params.len() {
                return Err(format!(
                    "function '{}' expects {} argument(s), got {}",
                    name,
                    function.params.len(),
                    args.len()
                ));
            }
            let mut frame = HashMap::new();
            for (param, value) in function.params.iter().zip(args.into_iter()) {
                frame.insert(param.clone(), value);
            }
            self.frames.push(frame);
            let result = self.exec_block(&function.body, false);
            self.frames.pop();
            let flow = result?;
            return match flow {
                Flow::Return(value) => Ok(value),
                Flow::Continue => Err(format!(
                    "function '{}' finished without a return value",
                    name
                )),
            };
        }
        self.builtin(name, args)
    }

    fn builtin(&mut self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        match name {
            "rgb" => {
                need_args(name, &args, 3)?;
                Ok(Value::Color(Color::rgb(
                    component(&args[0], "rgb")?,
                    component(&args[1], "rgb")?,
                    component(&args[2], "rgb")?,
                )))
            }
            "rgba" => {
                need_args(name, &args, 4)?;
                Ok(Value::Color(Color::rgba(
                    component(&args[0], "rgba")?,
                    component(&args[1], "rgba")?,
                    component(&args[2], "rgba")?,
                    component(&args[3], "rgba")?,
                )))
            }
            "mix" => {
                need_args(name, &args, 3)?;
                let a = color_arg(&args[0], "mix argument 1")?;
                let b = color_arg(&args[1], "mix argument 2")?;
                let t = num_arg(&args[2], "mix amount")?;
                if !(0.0..=1.0).contains(&t) {
                    return Err("mix amount must be between 0 and 1".to_string());
                }
                Ok(Value::Color(a.mix(b, t as f32)))
            }
            "upper" | "lower" => {
                need_args(name, &args, 1)?;
                let text = str_arg(&args[0], name)?;
                Ok(Value::Str(if name == "upper" {
                    text.to_uppercase()
                } else {
                    text.to_lowercase()
                }))
            }
            "len" => {
                need_args(name, &args, 1)?;
                match &args[0] {
                    Value::Str(s) => Ok(Value::Num(s.chars().count() as f64)),
                    Value::List(items) => Ok(Value::Num(items.len() as f64)),
                    Value::Map(map) => Ok(Value::Num(map.len() as f64)),
                    other => Err(format!("len needs text, a list or a map, found {}", other.type_name())),
                }
            }
            "join" => {
                need_args(name, &args, 2)?;
                let items = match &args[0] {
                    Value::List(items) => items,
                    other => return Err(format!("join needs a list, found {}", other.type_name())),
                };
                let sep = str_arg(&args[1], "join separator")?;
                let mut out = Vec::new();
                for item in items {
                    out.push(value_text(item)?);
                }
                Ok(Value::Str(out.join(&sep)))
            }
            "str" => {
                need_args(name, &args, 1)?;
                Ok(Value::Str(value_text(&args[0])?))
            }
            "min" | "max" => {
                need_args(name, &args, 2)?;
                let a = num_arg(&args[0], name)?;
                let b = num_arg(&args[1], name)?;
                Ok(Value::Num(if name == "min" { a.min(b) } else { a.max(b) }))
            }
            "clamp" => {
                need_args(name, &args, 3)?;
                let value = num_arg(&args[0], "clamp value")?;
                let low = num_arg(&args[1], "clamp minimum")?;
                let high = num_arg(&args[2], "clamp maximum")?;
                if low > high {
                    return Err("clamp minimum is greater than its maximum".to_string());
                }
                Ok(Value::Num(value.max(low).min(high)))
            }
            other => Err(format!("unknown function '{}'", other)),
        }
    }
}

fn numeric(
    a: Value,
    b: Value,
    op: BinaryOp,
    f: impl FnOnce(f64, f64) -> f64,
) -> Result<Value, String> {
    let symbol = match op {
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::Mod => "%",
        _ => "?",
    };
    match (a, b) {
        (Value::Num(a), Value::Num(b)) => Ok(Value::Num(f(a, b))),
        (a, b) => Err(format!(
            "'{}' needs two numbers, found {} and {}",
            symbol,
            a.type_name(),
            b.type_name()
        )),
    }
}

fn need_args(name: &str, args: &[Value], count: usize) -> Result<(), String> {
    if args.len() == count {
        Ok(())
    } else {
        Err(format!(
            "{} expects {} argument(s), got {}",
            name,
            count,
            args.len()
        ))
    }
}

fn num_arg(value: &Value, what: &str) -> Result<f64, String> {
    match value {
        Value::Num(n) => Ok(*n),
        other => Err(format!("{} needs a number, found {}", what, other.type_name())),
    }
}

fn str_arg(value: &Value, what: &str) -> Result<String, String> {
    match value {
        Value::Str(s) => Ok(s.clone()),
        other => Err(format!("{} needs text, found {}", what, other.type_name())),
    }
}

fn color_arg(value: &Value, what: &str) -> Result<Color, String> {
    match value {
        Value::Color(c) => Ok(*c),
        other => Err(format!(
            "{} needs a colour, found {}",
            what,
            other.type_name()
        )),
    }
}

fn component(value: &Value, func: &str) -> Result<u8, String> {
    let n = num_arg(value, &format!("{} component", func))?;
    if n.fract() != 0.0 || n < 0.0 || n > 255.0 {
        return Err(format!(
            "{} component must be a whole number from 0 to 255",
            func
        ));
    }
    Ok(n as u8)
}

fn value_text(value: &Value) -> Result<String, String> {
    match value {
        Value::Null => Ok("null".to_string()),
        Value::Bool(true) => Ok("true".to_string()),
        Value::Bool(false) => Ok("false".to_string()),
        Value::Num(n) => Ok(format!("{}", n)),
        Value::Str(s) => Ok(s.clone()),
        Value::Color(c) => {
            if c.a == 255 {
                Ok(format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b))
            } else {
                Ok(format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a))
            }
        }
        other => Err(format!("cannot turn {} into text", other.type_name())),
    }
}
