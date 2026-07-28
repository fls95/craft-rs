use std::{fmt, iter::Peekable, str::CharIndices};

use crate::{
    report::{Position, Report},
    token::{Token, TokenKind, TokenValue},
};

#[derive(Debug, PartialEq)]
pub enum ScannerErrorKind {
    UnexpectedCharacter,
    UnterminatedString,
}

#[derive(Debug, PartialEq)]
pub struct ScannerError {
    pos: usize,
    kind: ScannerErrorKind,
    what: String,
}

impl Position for ScannerError {
    fn get_pos(&self) -> usize {
        self.pos
    }
}

impl fmt::Display for ScannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.what)
    }
}

impl Report for ScannerError {}

pub struct Scanner;

impl Scanner {
    pub fn scan(source: &str) -> Result<Vec<Token>, Vec<ScannerError>> {
        let mut tokens = Vec::new();
        let mut errors = Vec::new();

        let mut iterator: Peekable<CharIndices<'_>> = source.char_indices().peekable();

        while let Some((pos, c)) = iterator.next() {
            match c {
                // Single character tokens.
                '(' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::LeftParen,
                        value: TokenValue::None,
                    });
                }
                ')' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::RightParen,
                        value: TokenValue::None,
                    });
                }
                '{' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::LeftBrace,
                        value: TokenValue::None,
                    });
                }
                '}' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::RightBrace,
                        value: TokenValue::None,
                    });
                }
                ',' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Comma,
                        value: TokenValue::None,
                    });
                }
                '.' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Dot,
                        value: TokenValue::None,
                    });
                }
                '-' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Minus,
                        value: TokenValue::None,
                    });
                }
                '+' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Plus,
                        value: TokenValue::None,
                    });
                }
                ';' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Semicolon,
                        value: TokenValue::None,
                    });
                }
                // Comments.
                // https://craftinginterpreters.com/scanning.html#longer-lexemes
                '/' if iterator.peek().is_some_and(|(_, c)| *c == '/') => {
                    // Consume second slash character.
                    iterator.next();

                    while iterator.peek().is_some_and(|(_, c)| *c != '\n') {
                        iterator.next();
                    }
                }
                '/' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Slash,
                        value: TokenValue::None,
                    });
                }
                '*' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Star,
                        value: TokenValue::None,
                    });
                }

                // One or two character tokens.
                '!' if iterator.peek().is_some_and(|(_, c)| *c == '=') => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::BangEqual,
                        value: TokenValue::None,
                    });

                    // We need to mark the second character as consumed.
                    iterator.next();
                }
                '!' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Bang,
                        value: TokenValue::None,
                    });
                }
                '=' if iterator.peek().is_some_and(|(_, c)| *c == '=') => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::EqualEqual,
                        value: TokenValue::None,
                    });

                    iterator.next();
                }
                '=' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Equal,
                        value: TokenValue::None,
                    });
                }
                '>' if iterator.peek().is_some_and(|(_, c)| *c == '=') => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::GreaterEqual,
                        value: TokenValue::None,
                    });

                    iterator.next();
                }
                '>' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Greater,
                        value: TokenValue::None,
                    });
                }
                '<' if iterator.peek().is_some_and(|(_, c)| *c == '=') => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::LessEqual,
                        value: TokenValue::None,
                    });

                    iterator.next();
                }
                '<' => {
                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Less,
                        value: TokenValue::None,
                    });
                }

                // Ignore whitespace, tab, carriage return and newline.
                ' ' | '\t' | '\r' | '\n' => {}

                // String literals.
                '"' => {
                    let mut literal = String::new();

                    while iterator.peek().is_some_and(|(_, c)| *c != '"') {
                        let (_, next_c) = iterator
                            .next()
                            .expect("peek with is_some_and, so there should be Some");

                        literal.push(next_c);
                    }

                    if iterator.next().is_some_and(|(_, c)| c == '"') {
                        tokens.push(Token {
                            pos,
                            kind: TokenKind::String,
                            value: TokenValue::String(literal),
                        });
                    } else {
                        errors.push(ScannerError {
                            pos,
                            kind: ScannerErrorKind::UnterminatedString,
                            what: literal,
                        });
                    }
                }

                // Number literals.
                '0'..='9' => {
                    let mut literal = c.to_string();

                    loop {
                        if iterator.peek().is_some_and(|(_, c)| c.is_ascii_digit()) {
                            let (_, next_c) = iterator
                                .next()
                                .expect("peek with is_some_and, so there should be Some");

                            literal.push(next_c);

                            continue;
                        }

                        if !literal.contains('.')
                            && iterator.peek().is_some_and(|(_, c)| *c == '.')
                            && iterator
                                .clone()
                                .nth(1)
                                .is_some_and(|(_, c)| c.is_ascii_digit())
                        {
                            literal.push('.');
                            // Consume dot.
                            iterator.next();

                            continue;
                        }

                        break;
                    }

                    tokens.push(Token {
                        pos,
                        kind: TokenKind::Number,
                        value: TokenValue::Number(
                            literal
                                .parse()
                                .expect(&format!("Number {literal} could not be parsed")),
                        ),
                    });
                }

                // Keywords and identifiers.
                'A'..='Z' | 'a'..='z' | '_' => {
                    let mut literal = String::from(c.to_string());

                    while iterator
                        .peek()
                        .is_some_and(|(_, c)| c.is_alphanumeric() || *c == '_')
                    {
                        let (_, next_c) = iterator
                            .next()
                            .expect("peek with is_some_and, so there should be Some");

                        literal.push(next_c);
                    }

                    match &literal[..] {
                        "and" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::And,
                                value: TokenValue::None,
                            });
                        }
                        "class" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Class,
                                value: TokenValue::None,
                            });
                        }
                        "else" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Else,
                                value: TokenValue::None,
                            });
                        }
                        "false" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::False,
                                value: TokenValue::None,
                            });
                        }
                        "for" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::For,
                                value: TokenValue::None,
                            });
                        }
                        "fun" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Fun,
                                value: TokenValue::None,
                            });
                        }
                        "if" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::If,
                                value: TokenValue::None,
                            });
                        }
                        "nil" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Nil,
                                value: TokenValue::None,
                            });
                        }
                        "or" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Or,
                                value: TokenValue::None,
                            });
                        }
                        "print" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Print,
                                value: TokenValue::None,
                            });
                        }
                        "return" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Return,
                                value: TokenValue::None,
                            });
                        }
                        "super" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Super,
                                value: TokenValue::None,
                            });
                        }
                        "this" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::This,
                                value: TokenValue::None,
                            });
                        }
                        "true" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::True,
                                value: TokenValue::None,
                            });
                        }
                        "var" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Var,
                                value: TokenValue::None,
                            });
                        }
                        "while" => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::While,
                                value: TokenValue::None,
                            });
                        }

                        _ => {
                            tokens.push(Token {
                                pos,
                                kind: TokenKind::Identifier,
                                value: TokenValue::Identifier(literal),
                            });
                        }
                    }
                }

                // Unexpected characters.
                _ => {
                    errors.push(ScannerError {
                        pos,
                        kind: ScannerErrorKind::UnexpectedCharacter,
                        what: c.to_string(),
                    });
                }
            }
        }

        tokens.push(Token {
            pos: source.len(),
            kind: TokenKind::Eof,
            value: TokenValue::None,
        });

        if errors.len() > 0 {
            return Err(errors);
        }

        Ok(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parentheses() {
        assert_eq!(
            Scanner::scan("()").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::LeftParen,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn braces() {
        assert_eq!(
            Scanner::scan("{}").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::LeftBrace,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::RightBrace,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn comma_dot_semicolon() {
        assert_eq!(
            Scanner::scan(",.;").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Comma,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::Dot,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Semicolon,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn minus_plus() {
        assert_eq!(
            Scanner::scan("-+").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Minus,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::Plus,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn slash_star() {
        assert_eq!(
            Scanner::scan("/*").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Slash,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::Star,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn comments() {
        let source = "//abc\n(//ab\n)///////////";

        assert_eq!(
            Scanner::scan(source).unwrap(),
            vec![
                Token {
                    pos: 6,
                    kind: TokenKind::LeftParen,
                    value: TokenValue::None
                },
                Token {
                    pos: 12,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None
                },
                Token {
                    pos: 24,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn bang_bang_equal() {
        assert_eq!(
            Scanner::scan("!!=").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Bang,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::BangEqual,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn equal_equal_equal() {
        assert_eq!(
            Scanner::scan("===").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::EqualEqual,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Equal,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn grater_greater_equal() {
        assert_eq!(
            Scanner::scan(">>=").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Greater,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::GreaterEqual,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn less_less_equal() {
        assert_eq!(
            Scanner::scan("<<=").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Less,
                    value: TokenValue::None
                },
                Token {
                    pos: 1,
                    kind: TokenKind::LessEqual,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn strings() {
        assert_eq!(
            Scanner::scan("\"a\nb\"").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::String,
                    value: TokenValue::String("a\nb".to_string())
                },
                Token {
                    pos: 5,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                },
            ]
        );
    }

    #[test]
    fn unterminated_string() {
        assert_eq!(
            Scanner::scan("\"abc").expect_err("Should have failed"),
            vec![ScannerError {
                pos: 0,
                kind: ScannerErrorKind::UnterminatedString,
                what: "abc".to_string()
            }]
        )
    }

    #[test]
    fn numbers() {
        assert_eq!(
            Scanner::scan("123").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Number,
                    value: TokenValue::Number(123.0)
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        // Integer and just dot.
        assert_eq!(
            Scanner::scan("123.").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Number,
                    value: TokenValue::Number(123.0)
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Dot,
                    value: TokenValue::None
                },
                Token {
                    pos: 4,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        // Decimal.
        assert_eq!(
            Scanner::scan("1.23").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Number,
                    value: TokenValue::Number(1.23)
                },
                Token {
                    pos: 4,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        // Decimal and just dot.
        assert_eq!(
            Scanner::scan("1.23.").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Number,
                    value: TokenValue::Number(1.23)
                },
                Token {
                    pos: 4,
                    kind: TokenKind::Dot,
                    value: TokenValue::None
                },
                Token {
                    pos: 5,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );
    }

    #[test]
    fn keywords() {
        assert_eq!(
            Scanner::scan("and").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::And,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("class").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Class,
                    value: TokenValue::None
                },
                Token {
                    pos: 5,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("else").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Else,
                    value: TokenValue::None
                },
                Token {
                    pos: 4,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("false").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::False,
                    value: TokenValue::None
                },
                Token {
                    pos: 5,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("for").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::For,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("fun").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Fun,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("if").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::If,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("nil").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Nil,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("or").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Or,
                    value: TokenValue::None
                },
                Token {
                    pos: 2,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("print").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None
                },
                Token {
                    pos: 5,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("return").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Return,
                    value: TokenValue::None
                },
                Token {
                    pos: 6,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("super").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Super,
                    value: TokenValue::None
                },
                Token {
                    pos: 5,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("this").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::This,
                    value: TokenValue::None
                },
                Token {
                    pos: 4,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("true").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::True,
                    value: TokenValue::None
                },
                Token {
                    pos: 4,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("var").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Var,
                    value: TokenValue::None
                },
                Token {
                    pos: 3,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("while").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::While,
                    value: TokenValue::None
                },
                Token {
                    pos: 5,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );
    }

    #[test]
    fn identifiers() {
        assert_eq!(
            Scanner::scan("orchid").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Identifier,
                    value: TokenValue::Identifier("orchid".to_string())
                },
                Token {
                    pos: 6,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("returned").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Identifier,
                    value: TokenValue::Identifier("returned".to_string())
                },
                Token {
                    pos: 8,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );

        assert_eq!(
            Scanner::scan("_").unwrap(),
            vec![
                Token {
                    pos: 0,
                    kind: TokenKind::Identifier,
                    value: TokenValue::Identifier("_".to_string())
                },
                Token {
                    pos: 1,
                    kind: TokenKind::Eof,
                    value: TokenValue::None
                }
            ]
        );
    }

    #[test]
    fn unexpected_characters() {
        assert_eq!(
            Scanner::scan("#@%").expect_err("Should have failed"),
            vec![
                ScannerError {
                    pos: 0,
                    kind: ScannerErrorKind::UnexpectedCharacter,
                    what: "#".to_string()
                },
                ScannerError {
                    pos: 1,
                    kind: ScannerErrorKind::UnexpectedCharacter,
                    what: "@".to_string()
                },
                ScannerError {
                    pos: 2,
                    kind: ScannerErrorKind::UnexpectedCharacter,
                    what: "%".to_string()
                },
            ]
        )
    }
}
