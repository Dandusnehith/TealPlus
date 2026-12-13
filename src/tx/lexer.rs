use super::ast::Literal;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum TokenKind {
    Identifier(String),
    Integer(i64),
    Float(f64),
    String(String),
    Symbol(&'static str),
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

impl Token {
    pub fn description(&self) -> String {
        match &self.kind {
            TokenKind::Identifier(value) => format!("'{value}'"),
            TokenKind::Integer(value) => format!("'{value}'"),
            TokenKind::Float(value) => format!("'{value}'"),
            TokenKind::String(_) => "string literal".to_owned(),
            TokenKind::Symbol(value) => format!("'{value}'"),
            TokenKind::Eof => "end of file".to_owned(),
        }
    }

    pub fn literal(&self) -> Option<Literal> {
        match &self.kind {
            TokenKind::Integer(value) => Some(Literal::Integer(*value)),
            TokenKind::Float(value) => Some(Literal::Float(*value)),
            TokenKind::String(value) => Some(Literal::String(value.clone())),
            TokenKind::Identifier(value) if value == "true" => Some(Literal::Bool(true)),
            TokenKind::Identifier(value) if value == "false" => Some(Literal::Bool(false)),
            TokenKind::Identifier(value) if value == "null" => Some(Literal::Null),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl std::fmt::Display for LexError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for LexError {}

pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(source).scan()
}

struct Lexer {
    chars: Vec<char>,
    offset: usize,
    line: usize,
    column: usize,
    tokens: Vec<Token>,
}

impl Lexer {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            offset: 0,
            line: 1,
            column: 1,
            tokens: Vec::new(),
        }
    }

    fn scan(mut self) -> Result<Vec<Token>, LexError> {
        while let Some(character) = self.peek() {
            if character.is_whitespace() {
                self.advance();
            } else if character == '#' || (character == '/' && self.peek_next() == Some('/')) {
                self.skip_line_comment();
            } else if character == '/' && self.peek_next() == Some('*') {
                self.skip_block_comment()?;
            } else if character.is_ascii_alphabetic() || character == '_' {
                self.identifier();
            } else if character.is_ascii_digit() {
                self.number()?;
            } else if character == '"' || character == '\'' {
                self.string(character)?;
            } else {
                self.symbol()?;
            }
        }
        self.push(TokenKind::Eof);
        Ok(self.tokens)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.offset).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.offset + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.offset += 1;
        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(character)
    }

    fn push(&mut self, kind: TokenKind) {
        self.push_at(kind, self.line, self.column);
    }

    fn push_at(&mut self, kind: TokenKind, line: usize, column: usize) {
        self.tokens.push(Token { kind, line, column });
    }

    fn skip_line_comment(&mut self) {
        while self.peek().is_some_and(|character| character != '\n') {
            self.advance();
        }
    }

    fn skip_block_comment(&mut self) -> Result<(), LexError> {
        let line = self.line;
        let column = self.column;
        self.advance();
        self.advance();
        let mut depth = 1usize;
        while depth > 0 {
            match (self.peek(), self.peek_next()) {
                (Some('/'), Some('*')) => {
                    self.advance();
                    self.advance();
                    depth += 1;
                }
                (Some('*'), Some('/')) => {
                    self.advance();
                    self.advance();
                    depth -= 1;
                }
                (Some(_), _) => {
                    self.advance();
                }
                (None, _) => {
                    return Err(LexError {
                        line,
                        column,
                        message: "unterminated block comment".to_owned(),
                    });
                }
            }
        }
        Ok(())
    }

    fn identifier(&mut self) {
        let line = self.line;
        let column = self.column;
        let start = self.offset;
        while self
            .peek()
            .is_some_and(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            self.advance();
        }
        self.push_at(
            TokenKind::Identifier(self.chars[start..self.offset].iter().collect()),
            line,
            column,
        );
    }

    fn number(&mut self) -> Result<(), LexError> {
        let line = self.line;
        let column = self.column;
        let start = self.offset;
        while self
            .peek()
            .is_some_and(|character| character.is_ascii_digit() || character == '_')
        {
            self.advance();
        }
        let is_float = if self.peek() == Some('.')
            && self
                .peek_next()
                .is_some_and(|character| character.is_ascii_digit())
        {
            self.advance();
            while self
                .peek()
                .is_some_and(|character| character.is_ascii_digit() || character == '_')
            {
                self.advance();
            }
            true
        } else {
            false
        };
        let is_float = if self
            .peek()
            .is_some_and(|character| character == 'e' || character == 'E')
        {
            let saved = self.offset;
            self.advance();
            if self
                .peek()
                .is_some_and(|character| character == '+' || character == '-')
            {
                self.advance();
            }
            let exponent_start = self.offset;
            while self
                .peek()
                .is_some_and(|character| character.is_ascii_digit() || character == '_')
            {
                self.advance();
            }
            if exponent_start == self.offset {
                self.offset = saved;
                self.column = column + self.chars[start..saved].len();
                is_float
            } else {
                true
            }
        } else {
            is_float
        };
        let text = self.chars[start..self.offset]
            .iter()
            .filter(|character| **character != '_')
            .collect::<String>();
        if is_float {
            let value = text.parse::<f64>().map_err(|_| LexError {
                line,
                column,
                message: format!("invalid numeric literal '{text}'"),
            })?;
            if !value.is_finite() {
                return Err(LexError {
                    line,
                    column,
                    message: "numeric literal is outside the supported range".to_owned(),
                });
            }
            self.push_at(TokenKind::Float(value), line, column);
        } else {
            let value = text.parse::<i64>().map_err(|_| LexError {
                line,
                column,
                message: format!("integer literal is outside the signed 64-bit range: '{text}'"),
            })?;
            self.push_at(TokenKind::Integer(value), line, column);
        }
        Ok(())
    }

    fn string(&mut self, quote: char) -> Result<(), LexError> {
        let line = self.line;
        let column = self.column;
        self.advance();
        let mut value = String::new();
        loop {
            match self.advance() {
                Some(character) if character == quote => {
                    self.push_at(TokenKind::String(value), line, column);
                    return Ok(());
                }
                Some('\\') => {
                    let Some(escaped) = self.advance() else {
                        break;
                    };
                    value.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        '\\' => '\\',
                        '"' => '"',
                        '\'' => '\'',
                        '0' => '\0',
                        other => {
                            return Err(LexError {
                                line: self.line,
                                column: self.column,
                                message: format!("unknown string escape '\\{other}'"),
                            });
                        }
                    });
                }
                Some('\n') => {
                    return Err(LexError {
                        line,
                        column,
                        message: "string literal cannot contain an unescaped newline".to_owned(),
                    });
                }
                Some(character) => value.push(character),
                None => break,
            }
        }
        Err(LexError {
            line,
            column,
            message: "unterminated string literal".to_owned(),
        })
    }

    fn symbol(&mut self) -> Result<(), LexError> {
        const SYMBOLS: &[&str] = &[
            "**=", "<<=", ">>=", "==", "!=", "<=", ">=", "->", "=>", "+=", "-=", "*=", "/=", "%=",
            "**", "<<", ">>", "&&", "||", "&=", "|=", "^=",
        ];
        let line = self.line;
        let column = self.column;
        for symbol in SYMBOLS {
            let chars = symbol.chars().collect::<Vec<_>>();
            if self.chars.get(self.offset..self.offset + chars.len()) == Some(chars.as_slice()) {
                for _ in 0..chars.len() {
                    self.advance();
                }
                self.push_at(TokenKind::Symbol(symbol), line, column);
                return Ok(());
            }
        }
        let character = self.advance().unwrap_or_default();
        if "(){}[],:;.+-*/%<>=!&|^~".contains(character) {
            self.push_at(
                TokenKind::Symbol(match character {
                    '(' => "(",
                    ')' => ")",
                    '{' => "{",
                    '}' => "}",
                    '[' => "[",
                    ']' => "]",
                    ',' => ",",
                    ':' => ":",
                    ';' => ";",
                    '.' => ".",
                    '+' => "+",
                    '-' => "-",
                    '*' => "*",
                    '/' => "/",
                    '%' => "%",
                    '<' => "<",
                    '>' => ">",
                    '=' => "=",
                    '!' => "!",
                    '&' => "&",
                    '|' => "|",
                    '^' => "^",
                    '~' => "~",
                    _ => unreachable!(),
                }),
                line,
                column,
            );
            return Ok(());
        }
        Err(LexError {
            line,
            column,
            message: format!("unexpected character '{character}'"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{TokenKind, lex};

    #[test]
    fn records_token_start_positions() {
        let tokens = lex("let value = 42;").unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Identifier("let".to_owned()));
        assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
        assert_eq!(tokens[3].kind, TokenKind::Integer(42));
        assert_eq!((tokens[3].line, tokens[3].column), (1, 13));
    }

    #[test]
    fn rejects_invalid_escapes_and_unterminated_block_comments() {
        assert!(
            lex("\"bad\\q\"")
                .unwrap_err()
                .message
                .contains("unknown string escape")
        );
        assert!(
            lex("/* not closed")
                .unwrap_err()
                .message
                .contains("unterminated block comment")
        );
    }
}
