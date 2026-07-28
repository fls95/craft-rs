#[derive(Debug, PartialEq, Copy, Clone)]
pub enum TokenKind {
    // Single-character tokens.
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Comma,
    Dot,
    Minus,
    Plus,
    Semicolon,
    Slash,
    Star,

    // One or two character tokens.
    Bang,
    BangEqual,
    Equal,
    EqualEqual,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,

    // Literals.
    String,
    Number,
    Identifier,

    // Keywords.
    And,
    Class,
    Else,
    False,
    Fun,
    For,
    If,
    Nil,
    Or,
    Print,
    Return,
    Super,
    This,
    True,
    Var,
    While,

    // End of file.
    Eof,
}

#[derive(Debug, PartialEq, Clone)]
pub enum TokenValue {
    None,
    Number(f64),
    String(String),
    Identifier(String),
}

// https://oxc.rs/docs/learn/performance.html#enum-sizes
// https://oxc.rs/docs/learn/performance.html#token
#[derive(Debug, PartialEq, Clone)]
pub struct Token {
    pub pos: usize,
    pub kind: TokenKind,
    pub value: TokenValue,
}

impl Token {
    pub fn unwrap_to_number(&self) -> f64 {
        match self.kind {
            TokenKind::Number => match self.value {
                TokenValue::Number(number) => number,
                _ => panic!("Token of kind Number should have had a corresponding variant value"),
            },
            _ => panic!("Token kind {:?} is not valid", self.kind),
        }
    }

    pub fn unwrap_to_string(&self) -> String {
        self.unwrap_to_string_ref().clone()
    }

    pub fn unwrap_to_string_ref(&self) -> &String {
        match self.kind {
            TokenKind::String => match self.value {
                TokenValue::String(ref string) => string,
                _ => panic!("Token of kind String should have had a corresponding variant value"),
            },
            TokenKind::Identifier => match self.value {
                TokenValue::Identifier(ref identifier) => identifier,
                _ => {
                    panic!("Token of kind Identifier should have had a corresponding variant value")
                }
            },
            _ => panic!("Token kind {:?} is not valid", self.kind),
        }
    }

    pub fn unwrap_to_identifier(&self) -> String {
        self.unwrap_to_identifier_ref().clone()
    }

    pub fn unwrap_to_identifier_ref(&self) -> &String {
        match self.kind {
            TokenKind::Identifier => match self.value {
                TokenValue::Identifier(ref identifier) => identifier,
                _ => {
                    panic!("Token of kind Identifier should have had a corresponding variant value")
                }
            },
            _ => panic!("Token kind {:?} is not valid", self.kind),
        }
    }
}
