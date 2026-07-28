use std::{fmt, iter::Peekable, vec::IntoIter};

use crate::{
    expr::{Expr, Literal},
    report::{Position, Report},
    stmt::Stmt,
    token::{Token, TokenKind},
};

#[derive(Debug, PartialEq)]
pub enum ParserErrorKind {
    // Primary.
    MissingRightParenthesis,
    ExpectedSuperclassMethodOrConstructor,
    ExpectedDotAfterSuper,
    ExpectedExpression,
    UnexpectedEOF,

    // Finish call.
    MissingRightParenthesisAfterArguments,
    MoreThan255Arguments,

    // Call.
    ExpectedPropertyNameAfterDot,

    // Assignment.
    AssignmentTargetNotValid,

    // Expression statement.
    MissingSemicolonAfterExpression,

    // Block.
    MissingRightBraceAfterBlock,

    // While statement.
    MissingLeftParenthesisBeforeWhileCondition,
    MissingRightParenthesisAfterWhileCondition,

    // Return statement.
    MissingSemicolonAfterReturnStatement,

    // Print statement.
    MissingSemicolonAfterPrintStatement,

    // If statement.
    MissingLeftParenthesisBeforeIfCondition,
    MissingRightParenthesisAfterIfCondition,

    // For statement.
    MissingLeftParenthesisBeforeForClauses,
    MissingSemicolonAfterLoopCondition,
    MissingRightParenthesisAfterForClauses,

    // Var declaration.
    MissingVariableName,
    MissingSemicolonAfterVarDeclaration,

    // Function.
    ExpectedFunctionName,
    ExpectedMethodName,
    MissingLeftParenthesisBeforeFunctionParameters,
    MissingLeftParenthesisBeforeMethodParameters,
    MoreThan255Parameters,
    ExpectedParameterName,
    MissingRightParenthesisAfterFunctionParameters,
    MissingRightParenthesisAfterMethodParameters,
    MissingLeftBraceBeforeFunctionBody,
    MissingLeftBraceBeforeMethodBody,

    // Class.
    ExpectedClassName,
    ExpectedSuperclassName,
    ClassCannotInheritFromItself,
    ExpectedLeftBraceBeforeClassBody,
    ExpectedRightBraceAfterClassBody,
}

#[derive(Debug, PartialEq)]
pub struct ParserError {
    pos: usize,
    kind: ParserErrorKind,
}

impl Position for ParserError {
    fn get_pos(&self) -> usize {
        self.pos
    }
}

impl fmt::Display for ParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.kind)
    }
}

impl Report for ParserError {}

enum FunctionKind {
    Function,
    Method,
}

pub struct Parser {
    tokens: Peekable<IntoIter<Token>>,
}

impl Parser {
    pub fn parse(tokens: Vec<Token>) -> Result<Vec<Stmt>, Vec<ParserError>> {
        let mut parser = Parser {
            tokens: tokens.into_iter().peekable(),
        };

        let mut statements = vec![];
        let mut errors = Vec::new();

        while parser.has_next_and(|t| !matches!(t.kind, TokenKind::Eof)) {
            let peeked_token_kind = parser.unwrap_peek_kind();

            match parser.declaration(peeked_token_kind) {
                Ok(stmt) => {
                    statements.push(stmt);
                }
                Err(err) => {
                    errors.push(err);
                    parser.synchronize();
                }
            }
        }

        if errors.len() > 0 {
            return Err(errors);
        }

        Ok(statements)
    }

    fn declaration(&mut self, peeked_token_kind: TokenKind) -> Result<Stmt, ParserError> {
        match peeked_token_kind {
            TokenKind::Class => {
                // Consume Class token.
                self.unwrap_next();

                self.class_declaration()
            }
            TokenKind::Fun => {
                // Consume Fun token.
                self.unwrap_next();

                self.function(FunctionKind::Function)
            }
            TokenKind::Var => {
                // Consume Var token.
                self.unwrap_next();

                self.var_declaration()
            }
            _ => self.statement(peeked_token_kind),
        }
    }

    fn class_declaration(&mut self) -> Result<Stmt, ParserError> {
        let Some(name) = self
            .has_next_and(|t| matches!(t.kind, TokenKind::Identifier))
            .then(|| self.unwrap_next())
        else {
            return Err(self.error(ParserErrorKind::ExpectedClassName));
        };

        let superclass = if self.has_next_and(|t| matches!(t.kind, TokenKind::Less)) {
            // Consume Less token.
            self.unwrap_next();

            let Some(superclass_name) = self
                .has_next_and(|t| matches!(t.kind, TokenKind::Identifier))
                .then(|| self.unwrap_next())
            else {
                return Err(self.error(ParserErrorKind::ExpectedSuperclassName));
            };

            if name.value == superclass_name.value {
                return Err(self.error(ParserErrorKind::ClassCannotInheritFromItself));
            }

            Some(Expr::Variable {
                name: superclass_name,
            })
        } else {
            None
        };

        if self.has_next_and(|t| matches!(t.kind, TokenKind::LeftBrace)) {
            // Consume LeftBrace token.
            self.unwrap_next();
        } else {
            return Err(self.error(ParserErrorKind::ExpectedLeftBraceBeforeClassBody));
        }

        let mut methods: Vec<Stmt> = vec![];

        while self.has_next_and(|t| !matches!(t.kind, TokenKind::RightBrace | TokenKind::Eof)) {
            methods.push(self.function(FunctionKind::Method)?);
        }

        if self.has_next_and(|t| matches!(t.kind, TokenKind::RightBrace)) {
            // Consume RightBrace token.
            self.unwrap_next();
        } else {
            return Err(self.error(ParserErrorKind::ExpectedRightBraceAfterClassBody));
        }

        Ok(Stmt::Class {
            name,
            methods,
            superclass,
        })
    }

    fn function(&mut self, kind: FunctionKind) -> Result<Stmt, ParserError> {
        let name = self
            .has_next_and(|t| matches!(t.kind, TokenKind::Identifier))
            .then(|| self.unwrap_next());

        let Some(name) = name else {
            return match kind {
                FunctionKind::Function => Err(self.error(ParserErrorKind::ExpectedFunctionName)),
                FunctionKind::Method => Err(self.error(ParserErrorKind::ExpectedMethodName)),
            };
        };

        if self.has_next_and(|t| matches!(t.kind, TokenKind::LeftParen)) {
            // Consume LeftParen token.
            self.unwrap_next();
        } else {
            return match kind {
                FunctionKind::Function => {
                    Err(self.error(ParserErrorKind::MissingLeftParenthesisBeforeFunctionParameters))
                }
                FunctionKind::Method => {
                    Err(self.error(ParserErrorKind::MissingLeftParenthesisBeforeMethodParameters))
                }
            };
        }

        let mut params: Vec<Token> = vec![];

        if self.has_next_and(|t| !matches!(t.kind, TokenKind::RightParen)) {
            loop {
                if params.len() >= 255 {
                    return Err(self.error(ParserErrorKind::MoreThan255Parameters));
                }

                if self.has_next_and(|t| matches!(t.kind, TokenKind::Identifier)) {
                    params.push(self.unwrap_next());
                } else {
                    return Err(self.error(ParserErrorKind::ExpectedParameterName));
                }

                if self.has_next_and(|t| matches!(t.kind, TokenKind::Comma)) {
                    // Consume Comma token.
                    self.unwrap_next();

                    continue;
                } else {
                    break;
                }
            }
        }

        if self.has_next_and(|t| matches!(t.kind, TokenKind::RightParen)) {
            // Consume RightParen token.
            self.unwrap_next();
        } else {
            return match kind {
                FunctionKind::Function => {
                    Err(self.error(ParserErrorKind::MissingRightParenthesisAfterFunctionParameters))
                }
                FunctionKind::Method => {
                    Err(self.error(ParserErrorKind::MissingRightParenthesisAfterMethodParameters))
                }
            };
        }

        if self.has_next_and(|t| matches!(t.kind, TokenKind::LeftBrace)) {
            // Consume LeftBrace token.
            self.unwrap_next();
        } else {
            return match kind {
                FunctionKind::Function => {
                    Err(self.error(ParserErrorKind::MissingLeftBraceBeforeFunctionBody))
                }
                FunctionKind::Method => {
                    Err(self.error(ParserErrorKind::MissingLeftBraceBeforeMethodBody))
                }
            };
        }

        let body = self.block()?;

        Ok(Stmt::Function { name, params, body })
    }

    fn var_declaration(&mut self) -> Result<Stmt, ParserError> {
        let name = if self.has_next_and(|t| matches!(t.kind, TokenKind::Identifier)) {
            self.unwrap_next()
        } else {
            return Err(self.error(ParserErrorKind::MissingVariableName));
        };

        let initializer = if self.has_next_and(|t| matches!(t.kind, TokenKind::Equal)) {
            // Consume Equal token.
            self.unwrap_next();

            Some(self.expression()?)
        } else {
            None
        };

        match self.peek_kind() {
            Some(TokenKind::Eof) => {
                // https://craftinginterpreters.com/statements-and-state.html#challenges
                Ok(Stmt::Var { name, initializer })
            }
            Some(TokenKind::Semicolon) => {
                // Consume Semicolon token.
                self.unwrap_next();

                Ok(Stmt::Var { name, initializer })
            }
            _ => Err(self.error(ParserErrorKind::MissingSemicolonAfterVarDeclaration)),
        }
    }

    fn statement(&mut self, peeked_token_kind: TokenKind) -> Result<Stmt, ParserError> {
        match peeked_token_kind {
            TokenKind::For => {
                // Consume For token.
                self.unwrap_next();

                self.for_statement()
            }
            TokenKind::If => {
                // Consume If token.
                self.unwrap_next();

                self.if_statement()
            }
            TokenKind::Print => {
                // Consume Print token.
                let keyword = self.unwrap_next();

                self.print_statement(keyword)
            }
            TokenKind::Return => {
                // Consume Return token.
                let keyword = self.unwrap_next();

                self.return_statement(keyword)
            }
            TokenKind::While => {
                // Consume While token.
                self.unwrap_next();

                self.while_statement()
            }
            TokenKind::LeftBrace => {
                // Consume LeftBrace token.
                self.unwrap_next();

                let statements = self.block()?;
                Ok(Stmt::Block { statements })
            }
            _ => self.expression_statement(),
        }
    }

    // https://craftinginterpreters.com/control-flow.html#for-loops
    fn for_statement(&mut self) -> Result<Stmt, ParserError> {
        if self.has_next_and(|t| matches!(t.kind, TokenKind::LeftParen)) {
            // Consume LeftParen token.
            self.unwrap_next();
        } else {
            return Err(self.error(ParserErrorKind::MissingLeftParenthesisBeforeForClauses));
        }

        // For loop parsing.

        let initialization = match self.peek_kind() {
            Some(TokenKind::Semicolon) => {
                // Consume Semicolon token.
                self.unwrap_next();

                None
            }
            Some(TokenKind::Var) => {
                // Consume Var token.
                self.unwrap_next();

                // Var declaration is in charge of requiring the semicolon after it.
                Some(self.var_declaration()?)
            }
            Some(_) => {
                // Expression statement is in charge of requiring the semicolon after it.
                Some(self.expression_statement()?)
            }
            _ => {
                panic!("should still have EOF token");
            }
        };

        let condition = match self.peek_kind() {
            Some(TokenKind::Semicolon) => {
                // Consume Semicolon token.
                self.unwrap_next();

                Expr::Literal {
                    literal: Literal::True,
                }
            }
            Some(_) => {
                let condition = self.expression()?;

                if self.has_next_and(|t| matches!(t.kind, TokenKind::Semicolon)) {
                    // Consume Semicolon token.
                    self.unwrap_next();

                    condition
                } else {
                    return Err(self.error(ParserErrorKind::MissingSemicolonAfterLoopCondition));
                }
            }
            _ => panic!("should still have EOF token"),
        };

        let afterthought = match self.peek_kind() {
            Some(TokenKind::RightParen) => {
                // Consume RightParen token.
                self.unwrap_next();

                None
            }
            Some(_) => {
                let afterthought = Some(self.expression()?);

                if self.has_next_and(|t| matches!(t.kind, TokenKind::RightParen)) {
                    // Consume RightParen token.
                    self.unwrap_next();

                    afterthought
                } else {
                    return Err(self.error(ParserErrorKind::MissingRightParenthesisAfterForClauses));
                }
            }
            _ => panic!("should still have EOF token"),
        };

        let peeked_token_kind = self.peek_kind().expect("should still have EOF token");
        let statement = self.statement(peeked_token_kind)?;

        // https://craftinginterpreters.com/control-flow.html#desugaring
        let body = match afterthought {
            Some(afterthought) => {
                let statements = vec![
                    statement,
                    // Afterthought expression, to expression statement at the end.
                    Stmt::Expression {
                        expression: afterthought,
                    },
                ];

                Box::new(Stmt::Block { statements })
            }
            None => Box::new(statement),
        };

        match initialization {
            Some(initialization) => {
                let statements = vec![initialization, Stmt::While { condition, body }];

                Ok(Stmt::Block { statements })
            }
            None => Ok(Stmt::While { condition, body }),
        }
    }

    fn if_statement(&mut self) -> Result<Stmt, ParserError> {
        if self.has_next_and(|t| matches!(t.kind, TokenKind::LeftParen)) {
            // Consume LeftParen token.
            self.unwrap_next();
        } else {
            return Err(self.error(ParserErrorKind::MissingLeftParenthesisBeforeIfCondition));
        }

        let condition = self.expression()?;

        if self.has_next_and(|t| matches!(t.kind, TokenKind::RightParen)) {
            // Consume RightParen token.
            self.unwrap_next();
        } else {
            return Err(self.error(ParserErrorKind::MissingRightParenthesisAfterIfCondition));
        }

        let peeked_token_kind = self.peek_kind().expect("should still have EOF token");
        let then_branch = Box::new(self.statement(peeked_token_kind)?);

        let else_branch = if self.has_next_and(|t| matches!(t.kind, TokenKind::Else)) {
            // Consume Else token.
            self.unwrap_next();

            let peeked_token_kind = self.peek_kind().expect("should still have EOF token");
            Some(Box::new(self.statement(peeked_token_kind)?))
        } else {
            None
        };

        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn print_statement(&mut self, keyword: Token) -> Result<Stmt, ParserError> {
        let expression = self.expression()?;

        match self.peek_kind() {
            Some(TokenKind::Eof) => {
                // https://craftinginterpreters.com/statements-and-state.html#challenges
                Ok(Stmt::Print {
                    keyword,
                    expression,
                })
            }
            Some(TokenKind::Semicolon) => {
                // Consume Semicolon token.
                self.unwrap_next();

                Ok(Stmt::Print {
                    keyword,
                    expression,
                })
            }
            _ => Err(self.error(ParserErrorKind::MissingSemicolonAfterPrintStatement)),
        }
    }

    fn return_statement(&mut self, keyword: Token) -> Result<Stmt, ParserError> {
        let value = if self.has_next_and(|t| !matches!(t.kind, TokenKind::Semicolon)) {
            Some(self.expression()?)
        } else {
            None
        };

        if self.has_next_and(|t| matches!(t.kind, TokenKind::Semicolon)) {
            // Consume Semicolon token.
            self.unwrap_next();

            Ok(Stmt::Return { keyword, value })
        } else {
            Err(self.error(ParserErrorKind::MissingSemicolonAfterReturnStatement))
        }
    }

    fn while_statement(&mut self) -> Result<Stmt, ParserError> {
        if self.has_next_and(|t| matches!(t.kind, TokenKind::LeftParen)) {
            // Consume LeftParen token.
            self.unwrap_next();
        } else {
            return Err(self.error(ParserErrorKind::MissingLeftParenthesisBeforeWhileCondition));
        }

        let condition = self.expression()?;

        if self.has_next_and(|t| matches!(t.kind, TokenKind::RightParen)) {
            // Consume RightParen token.
            self.unwrap_next();
        } else {
            return Err(self.error(ParserErrorKind::MissingRightParenthesisAfterWhileCondition));
        }

        let peeked_token_kind = self.peek_kind().expect("should still have EOF token");
        let body = Box::new(self.statement(peeked_token_kind)?);

        Ok(Stmt::While { condition, body })
    }

    // https://craftinginterpreters.com/statements-and-state.html#block-syntax-and-semantics
    fn block(&mut self) -> Result<Vec<Stmt>, ParserError> {
        let mut statements = vec![];

        while self.has_next_and(|t| !matches!(t.kind, TokenKind::RightBrace | TokenKind::Eof)) {
            let peeked_token_kind = self.unwrap_peek_kind();

            statements.push(self.declaration(peeked_token_kind)?);
        }

        if self.has_next_and(|t| matches!(t.kind, TokenKind::RightBrace)) {
            // Consume RightBrace token.
            self.unwrap_next();

            Ok(statements)
        } else {
            Err(self.error(ParserErrorKind::MissingRightBraceAfterBlock))
        }
    }

    fn expression_statement(&mut self) -> Result<Stmt, ParserError> {
        let expression = self.expression()?;

        match self.peek_kind() {
            Some(TokenKind::Eof) => {
                // No need to consume Eof token, `parse` will finish once it peeks it.
                // We are allowing the very last expression to finish WITHOUT a semicolon,
                // so our REPL supports both statements and single (last) expressions.
                // https://craftinginterpreters.com/statements-and-state.html#challenges
                Ok(Stmt::Expression { expression })
            }
            Some(TokenKind::Semicolon) => {
                // Consume Semicolon token.
                self.unwrap_next();

                Ok(Stmt::Expression { expression })
            }
            _ => Err(self.error(ParserErrorKind::MissingSemicolonAfterExpression)),
        }
    }

    fn expression(&mut self) -> Result<Expr, ParserError> {
        self.assignment()
    }

    fn assignment(&mut self) -> Result<Expr, ParserError> {
        let expr = self.logic_or()?;

        if self.has_next_and(|t| matches!(t.kind, TokenKind::Equal)) {
            // Consume Equal token.
            self.unwrap_next();

            let value = Box::new(self.assignment()?);

            match expr {
                Expr::Variable { name } => Ok(Expr::Assign { name, value }),
                Expr::Get { object, name } => Ok(Expr::Set {
                    object,
                    name,
                    value,
                }),
                _ => Err(self.error(ParserErrorKind::AssignmentTargetNotValid)),
            }
        } else {
            Ok(expr)
        }
    }

    fn logic_or(&mut self) -> Result<Expr, ParserError> {
        let mut expr = self.logic_and()?;

        while self.has_next_and(|t| matches!(t.kind, TokenKind::Or)) {
            expr = Expr::Logical {
                lhs: Box::new(expr),
                operator: self.unwrap_next(),
                rhs: Box::new(self.logic_and()?),
            };
        }

        Ok(expr)
    }

    fn logic_and(&mut self) -> Result<Expr, ParserError> {
        let mut expr = self.equality()?;

        while self.has_next_and(|t| matches!(t.kind, TokenKind::And)) {
            expr = Expr::Logical {
                lhs: Box::new(expr),
                operator: self.unwrap_next(),
                rhs: Box::new(self.equality()?),
            };
        }

        Ok(expr)
    }

    fn equality(&mut self) -> Result<Expr, ParserError> {
        let keep_nesting_f =
            |token: &Token| matches!(token.kind, TokenKind::BangEqual | TokenKind::EqualEqual);
        let next_higher_precedence_f = Parser::comparison;

        self.handle_left_associative_binary_op(keep_nesting_f, next_higher_precedence_f)
    }

    fn comparison(&mut self) -> Result<Expr, ParserError> {
        let keep_nesting_f = |token: &Token| {
            matches!(
                token.kind,
                TokenKind::Greater
                    | TokenKind::GreaterEqual
                    | TokenKind::Less
                    | TokenKind::LessEqual
            )
        };
        let next_higher_precedence_f = Parser::term;

        self.handle_left_associative_binary_op(keep_nesting_f, next_higher_precedence_f)
    }

    fn term(&mut self) -> Result<Expr, ParserError> {
        let keep_nesting_f =
            |token: &Token| matches!(token.kind, TokenKind::Minus | TokenKind::Plus);
        let next_higher_precedence_f = Parser::factor;

        self.handle_left_associative_binary_op(keep_nesting_f, next_higher_precedence_f)
    }

    fn factor(&mut self) -> Result<Expr, ParserError> {
        let keep_nesting_f =
            |token: &Token| matches!(token.kind, TokenKind::Slash | TokenKind::Star);
        let next_higher_precedence_f = Parser::unary;

        self.handle_left_associative_binary_op(keep_nesting_f, next_higher_precedence_f)
    }

    fn unary(&mut self) -> Result<Expr, ParserError> {
        if self.has_next_and(|t| matches!(t.kind, TokenKind::Minus | TokenKind::Bang)) {
            Ok(Expr::Unary {
                operator: self.unwrap_next(),
                rhs: Box::new(self.unary()?),
            })
        } else {
            self.call()
        }
    }

    fn call(&mut self) -> Result<Expr, ParserError> {
        let mut expr = self.primary()?;

        loop {
            if self.has_next_and(|t| matches!(t.kind, TokenKind::LeftParen)) {
                // Consume LeftParen token.
                self.unwrap_next();

                expr = self.finish_call(Box::new(expr))?;
            } else if self.has_next_and(|t| matches!(t.kind, TokenKind::Dot)) {
                // Consume Dot token.
                self.unwrap_next();

                let name = self
                    .has_next_and(|t| matches!(t.kind, TokenKind::Identifier))
                    .then(|| self.unwrap_next());

                let Some(name) = name else {
                    return Err(self.error(ParserErrorKind::ExpectedPropertyNameAfterDot));
                };

                expr = Expr::Get {
                    object: Box::new(expr),
                    name: name,
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn finish_call(&mut self, callee: Box<Expr>) -> Result<Expr, ParserError> {
        let mut arguments = vec![];

        if self.has_next_and(|t| !matches!(t.kind, TokenKind::RightParen)) {
            loop {
                if arguments.len() >= 255 {
                    return Err(self.error(ParserErrorKind::MoreThan255Arguments));
                }

                arguments.push(self.expression()?);

                if self.has_next_and(|t| matches!(t.kind, TokenKind::Comma)) {
                    // Consume Comma token.
                    self.unwrap_next();

                    continue;
                } else {
                    break;
                }
            }
        }

        let right_paren = if self.has_next_and(|t| matches!(t.kind, TokenKind::RightParen)) {
            // Consume RightParen token and return it.
            self.unwrap_next()
        } else {
            return Err(self.error(ParserErrorKind::MissingRightParenthesisAfterArguments));
        };

        Ok(Expr::Call {
            callee,
            right_paren,
            arguments,
        })
    }

    fn primary(&mut self) -> Result<Expr, ParserError> {
        let expr = match self.peek_kind().expect("should still have EOF token") {
            TokenKind::True => {
                // Consume True token.
                self.unwrap_next();

                Expr::Literal {
                    literal: Literal::True,
                }
            }
            TokenKind::False => {
                // Consume False token.
                self.unwrap_next();

                Expr::Literal {
                    literal: Literal::False,
                }
            }
            TokenKind::Nil => {
                // Consume Nil token.
                self.unwrap_next();

                Expr::Literal {
                    literal: Literal::Nil,
                }
            }
            TokenKind::Number => {
                // Consume Number token.
                let token = self.unwrap_next();

                Expr::Literal {
                    literal: Literal::Number(token.unwrap_to_number()),
                }
            }
            TokenKind::String => {
                // Consume String token.
                let token = self.unwrap_next();

                Expr::Literal {
                    literal: Literal::String(token.unwrap_to_string()),
                }
            }
            TokenKind::LeftParen => {
                // Consume LeftParen token.
                self.unwrap_next();

                let expr = self.expression()?;

                if self.has_next_and(|t| matches!(t.kind, TokenKind::RightParen)) {
                    // Consume RightParen token.
                    self.unwrap_next();

                    Expr::Grouping {
                        expr: Box::new(expr),
                    }
                } else {
                    return Err(self.error(ParserErrorKind::MissingRightParenthesis));
                }
            }
            TokenKind::This => {
                // Consume This token.
                let keyword = self.unwrap_next();

                Expr::This { keyword }
            }
            TokenKind::Identifier => {
                // Consume Identifier token.
                let token = self.unwrap_next();

                Expr::Variable { name: token }
            }
            TokenKind::Super => {
                // Consume Super token.
                let keyword = self.unwrap_next();

                if self.has_next_and(|t| matches!(t.kind, TokenKind::Dot)) {
                    // Consume Dot token.
                    self.unwrap_next();

                    let Some(method_name_or_ctor) = self
                        .has_next_and(|t| matches!(t.kind, TokenKind::Identifier))
                        .then(|| self.unwrap_next())
                    else {
                        return Err(
                            self.error(ParserErrorKind::ExpectedSuperclassMethodOrConstructor)
                        );
                    };

                    Expr::Super {
                        keyword,
                        method_name_or_ctor,
                    }
                } else {
                    return Err(self.error(ParserErrorKind::ExpectedDotAfterSuper));
                }
            }
            TokenKind::Eof => {
                // Do NOT consume Eof token ❌.
                // The `error` method should still be able to `peek` ahead.

                return Err(self.error(ParserErrorKind::UnexpectedEOF));
            }
            _ => {
                // Do not consume the token here ❌.
                // The `error` method will indicate the position of the offending token,
                // while the `synchronize` method will consume as many tokens as needed.

                return Err(self.error(ParserErrorKind::ExpectedExpression));
            }
        };

        Ok(expr)
    }

    // https://craftinginterpreters.com/parsing-expressions.html#syntax-errors
    // https://craftinginterpreters.com/statements-and-state.html#parsing-variables
    fn synchronize(&mut self) {
        while self.has_next_and(|t| !matches!(t.kind, TokenKind::Eof)) {
            match self.unwrap_peek_kind() {
                TokenKind::Class
                | TokenKind::Fun
                | TokenKind::Var
                | TokenKind::For
                | TokenKind::If
                | TokenKind::While
                | TokenKind::Print
                | TokenKind::Return => {
                    break;
                }
                TokenKind::Semicolon => {
                    // Consume Semicolon token.
                    self.unwrap_next();
                    break;
                }
                _ => {
                    // Consume next token.
                    self.unwrap_next();
                }
            }
        }
    }

    // Parser utils.

    fn error(&mut self, kind: ParserErrorKind) -> ParserError {
        let pos = self.tokens.peek().expect("should still have EOF token").pos;

        ParserError { pos, kind }
    }

    fn has_next_and(&mut self, check_f: fn(&Token) -> bool) -> bool {
        self.tokens.peek().is_some_and(check_f)
    }

    fn unwrap_next(&mut self) -> Token {
        self.tokens
            .next()
            .expect("should have been prechecked by has_next_and or alike")
    }

    fn peek_kind(&mut self) -> Option<TokenKind> {
        self.tokens.peek().map(|t| t.kind)
    }

    fn unwrap_peek_kind(&mut self) -> TokenKind {
        self.peek_kind()
            .expect("should have been prechecked by has_next_and or alike")
    }

    fn handle_left_associative_binary_op(
        &mut self,
        keep_nesting_f: fn(&Token) -> bool,
        next_higher_precedence_f: fn(&mut Self) -> Result<Expr, ParserError>,
    ) -> Result<Expr, ParserError> {
        let mut expr = next_higher_precedence_f(self)?;

        while self.has_next_and(keep_nesting_f) {
            expr = Expr::Binary {
                lhs: Box::new(expr),
                operator: self.unwrap_next(),
                rhs: Box::new(next_higher_precedence_f(self)?),
            };
        }

        Ok(expr)
    }
}

#[cfg(test)]
mod tests {
    use crate::token::TokenValue;

    use super::*;

    fn none_tkn(kind: TokenKind) -> Token {
        Token {
            pos: 0,
            kind,
            value: TokenValue::None,
        }
    }

    fn number_tkn(val: f64) -> Token {
        Token {
            pos: 0,
            kind: TokenKind::Number,
            value: TokenValue::Number(val),
        }
    }

    fn string_tkn(val: String) -> Token {
        Token {
            pos: 0,
            kind: TokenKind::String,
            value: TokenValue::String(val),
        }
    }

    fn identifier_tkn(val: String) -> Token {
        Token {
            pos: 0,
            kind: TokenKind::Identifier,
            value: TokenValue::Identifier(val),
        }
    }

    fn build_expr_stmt(mut tokens: Vec<Token>) -> Vec<Stmt> {
        tokens.push(none_tkn(TokenKind::Semicolon));
        tokens.push(none_tkn(TokenKind::Eof));

        Parser::parse(tokens).unwrap()
    }

    fn build_expected_expr_stmt(expression: Expr) -> Vec<Stmt> {
        vec![Stmt::Expression { expression }]
    }

    #[test]
    fn primary_nil() {
        let parsed = build_expr_stmt(vec![none_tkn(TokenKind::Nil)]);
        let expected = build_expected_expr_stmt(Expr::Literal {
            literal: Literal::Nil,
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_true() {
        let parsed = build_expr_stmt(vec![none_tkn(TokenKind::True)]);
        let expected = build_expected_expr_stmt(Expr::Literal {
            literal: Literal::True,
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_false() {
        let parsed = build_expr_stmt(vec![none_tkn(TokenKind::False)]);
        let expected = build_expected_expr_stmt(Expr::Literal {
            literal: Literal::False,
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_number() {
        let parsed = build_expr_stmt(vec![number_tkn(123.456)]);
        let expected = build_expected_expr_stmt(Expr::Literal {
            literal: Literal::Number(123.456),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_string() {
        let parsed = build_expr_stmt(vec![string_tkn("hello_world".to_string())]);
        let expected = build_expected_expr_stmt(Expr::Literal {
            literal: Literal::String("hello_world".to_string()),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_grouping() {
        let parsed = build_expr_stmt(vec![
            none_tkn(TokenKind::LeftParen),
            none_tkn(TokenKind::True),
            none_tkn(TokenKind::RightParen),
        ]);
        let expected = build_expected_expr_stmt(Expr::Grouping {
            expr: Box::new(Expr::Literal {
                literal: Literal::True,
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_this() {
        let parsed = build_expr_stmt(vec![none_tkn(TokenKind::This)]);
        let expected = build_expected_expr_stmt(Expr::This {
            keyword: none_tkn(TokenKind::This),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_var() {
        let parsed = build_expr_stmt(vec![identifier_tkn("abc".to_string())]);
        let expected = build_expected_expr_stmt(Expr::Variable {
            name: identifier_tkn("abc".to_string()),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn primary_super() {
        let parsed = build_expr_stmt(vec![
            none_tkn(TokenKind::Super),
            none_tkn(TokenKind::Dot),
            identifier_tkn("abc".to_string()),
        ]);
        let expected = build_expected_expr_stmt(Expr::Super {
            keyword: none_tkn(TokenKind::Super),
            method_name_or_ctor: identifier_tkn("abc".to_string()),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn call() {
        let parsed = build_expr_stmt(vec![
            identifier_tkn("abc".to_string()),
            none_tkn(TokenKind::LeftParen),
            number_tkn(1.0),
            none_tkn(TokenKind::Comma),
            number_tkn(2.0),
            none_tkn(TokenKind::Comma),
            number_tkn(3.0),
            none_tkn(TokenKind::RightParen),
        ]);
        let expected = build_expected_expr_stmt(Expr::Call {
            callee: Box::new(Expr::Variable {
                name: identifier_tkn("abc".to_string()),
            }),
            right_paren: none_tkn(TokenKind::RightParen),
            arguments: vec![
                Expr::Literal {
                    literal: Literal::Number(1.0),
                },
                Expr::Literal {
                    literal: Literal::Number(2.0),
                },
                Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            ],
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::LeftParen),
            number_tkn(3.0),
            none_tkn(TokenKind::RightParen),
            none_tkn(TokenKind::Dot),
            identifier_tkn("b".to_string()),
        ]);
        let expected = build_expected_expr_stmt(Expr::Get {
            object: Box::new(Expr::Call {
                callee: Box::new(Expr::Variable {
                    name: identifier_tkn("a".to_string()),
                }),
                right_paren: none_tkn(TokenKind::RightParen),
                arguments: vec![Expr::Literal {
                    literal: Literal::Number(3.0),
                }],
            }),
            name: identifier_tkn("b".to_string()),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn unary() {
        let parsed = build_expr_stmt(vec![none_tkn(TokenKind::Minus), number_tkn(2.0)]);
        let expected = build_expected_expr_stmt(Expr::Unary {
            operator: none_tkn(TokenKind::Minus),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(2.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![none_tkn(TokenKind::Bang), none_tkn(TokenKind::False)]);
        let expected = build_expected_expr_stmt(Expr::Unary {
            operator: none_tkn(TokenKind::Bang),
            rhs: Box::new(Expr::Literal {
                literal: Literal::False,
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn factor() {
        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::Slash),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::Slash),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::Star),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::Star),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn term() {
        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::Minus),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::Minus),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::Plus),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::Plus),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn comparison() {
        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::Greater),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::Greater),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::GreaterEqual),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::GreaterEqual),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::Less),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::Less),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::LessEqual),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::LessEqual),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn equality() {
        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::BangEqual),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::BangEqual),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            number_tkn(3.0),
            none_tkn(TokenKind::EqualEqual),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: none_tkn(TokenKind::EqualEqual),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn logical() {
        let parsed = build_expr_stmt(vec![
            none_tkn(TokenKind::False),
            none_tkn(TokenKind::Or),
            none_tkn(TokenKind::True),
        ]);
        let expected = build_expected_expr_stmt(Expr::Logical {
            lhs: Box::new(Expr::Literal {
                literal: Literal::False,
            }),
            operator: none_tkn(TokenKind::Or),
            rhs: Box::new(Expr::Literal {
                literal: Literal::True,
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            none_tkn(TokenKind::True),
            none_tkn(TokenKind::And),
            none_tkn(TokenKind::True),
        ]);
        let expected = build_expected_expr_stmt(Expr::Logical {
            lhs: Box::new(Expr::Literal {
                literal: Literal::True,
            }),
            operator: none_tkn(TokenKind::And),
            rhs: Box::new(Expr::Literal {
                literal: Literal::True,
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn assignment() {
        let parsed = build_expr_stmt(vec![
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::Equal),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Assign {
            name: identifier_tkn("a".to_string()),
            value: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);

        let parsed = build_expr_stmt(vec![
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::Dot),
            identifier_tkn("b".to_string()),
            none_tkn(TokenKind::Dot),
            identifier_tkn("c".to_string()),
            none_tkn(TokenKind::Equal),
            number_tkn(3.0),
        ]);
        let expected = build_expected_expr_stmt(Expr::Set {
            object: Box::new(Expr::Get {
                object: Box::new(Expr::Variable {
                    name: identifier_tkn("a".to_string()),
                }),
                name: identifier_tkn("b".to_string()),
            }),
            name: identifier_tkn("c".to_string()),
            value: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        });

        assert_eq!(parsed, expected);
    }

    #[test]
    fn block() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::LeftBrace),
            none_tkn(TokenKind::Print),
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Print),
            identifier_tkn("b".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::RightBrace),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Block {
            statements: vec![
                Stmt::Print {
                    keyword: none_tkn(TokenKind::Print),
                    expression: Expr::Variable {
                        name: identifier_tkn("a".to_string()),
                    },
                },
                Stmt::Print {
                    keyword: none_tkn(TokenKind::Print),
                    expression: Expr::Variable {
                        name: identifier_tkn("b".to_string()),
                    },
                },
            ],
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn while_statement() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::While),
            none_tkn(TokenKind::LeftParen),
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::RightParen),
            none_tkn(TokenKind::Print),
            identifier_tkn("b".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::While {
            condition: Expr::Variable {
                name: identifier_tkn("a".to_string()),
            },
            body: Box::new(Stmt::Print {
                keyword: none_tkn(TokenKind::Print),
                expression: Expr::Variable {
                    name: identifier_tkn("b".to_string()),
                },
            }),
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn for_statement() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::For),
            none_tkn(TokenKind::LeftParen),
            // Initialization.
            none_tkn(TokenKind::Var),
            identifier_tkn("i".to_string()),
            none_tkn(TokenKind::Equal),
            number_tkn(0.0),
            none_tkn(TokenKind::Semicolon),
            // Condition.
            identifier_tkn("i".to_string()),
            none_tkn(TokenKind::Less),
            number_tkn(3.0),
            none_tkn(TokenKind::Semicolon),
            // Afterthought.
            identifier_tkn("i".to_string()),
            none_tkn(TokenKind::Equal),
            identifier_tkn("i".to_string()),
            none_tkn(TokenKind::Plus),
            number_tkn(1.0),
            none_tkn(TokenKind::RightParen),
            // Body.
            none_tkn(TokenKind::Print),
            identifier_tkn("i".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();

        let afterthought = Stmt::Expression {
            expression: Expr::Assign {
                name: identifier_tkn("i".to_string()),
                value: Box::new(Expr::Binary {
                    lhs: Box::new(Expr::Variable {
                        name: identifier_tkn("i".to_string()),
                    }),
                    operator: none_tkn(TokenKind::Plus),
                    rhs: Box::new(Expr::Literal {
                        literal: Literal::Number(1.0),
                    }),
                }),
            },
        };

        let body = Stmt::Block {
            statements: vec![
                Stmt::Print {
                    keyword: none_tkn(TokenKind::Print),
                    expression: Expr::Variable {
                        name: identifier_tkn("i".to_string()),
                    },
                },
                afterthought,
            ],
        };

        let initialization = Stmt::Var {
            name: identifier_tkn("i".to_string()),
            initializer: Some(Expr::Literal {
                literal: Literal::Number(0.0),
            }),
        };

        let condition = Expr::Binary {
            lhs: Box::new(Expr::Variable {
                name: identifier_tkn("i".to_string()),
            }),
            operator: none_tkn(TokenKind::Less),
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let expected = vec![Stmt::Block {
            statements: vec![
                initialization,
                Stmt::While {
                    condition,
                    body: Box::new(body),
                },
            ],
        }];

        assert_eq!(parsed, expected);

        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::For),
            none_tkn(TokenKind::LeftParen),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::RightParen),
            none_tkn(TokenKind::Print),
            number_tkn(3.0),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();

        let expected = vec![Stmt::While {
            condition: Expr::Literal {
                literal: Literal::True,
            },
            body: Box::new(Stmt::Print {
                keyword: none_tkn(TokenKind::Print),
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }),
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn return_statement() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::Return),
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Return {
            keyword: none_tkn(TokenKind::Return),
            value: Some(Expr::Variable {
                name: identifier_tkn("a".to_string()),
            }),
        }];

        assert_eq!(parsed, expected);

        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::Return),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Return {
            keyword: none_tkn(TokenKind::Return),
            value: None,
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn print_statement() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::Print),
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Print {
            keyword: none_tkn(TokenKind::Print),
            expression: Expr::Variable {
                name: identifier_tkn("a".to_string()),
            },
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn if_statement() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::If),
            none_tkn(TokenKind::LeftParen),
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::RightParen),
            none_tkn(TokenKind::Print),
            identifier_tkn("b".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::If {
            condition: Expr::Variable {
                name: identifier_tkn("a".to_string()),
            },
            then_branch: Box::new(Stmt::Print {
                keyword: none_tkn(TokenKind::Print),
                expression: Expr::Variable {
                    name: identifier_tkn("b".to_string()),
                },
            }),
            else_branch: None,
        }];

        assert_eq!(parsed, expected);

        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::If),
            none_tkn(TokenKind::LeftParen),
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::RightParen),
            none_tkn(TokenKind::Print),
            identifier_tkn("b".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Else),
            none_tkn(TokenKind::Print),
            identifier_tkn("c".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::If {
            condition: Expr::Variable {
                name: identifier_tkn("a".to_string()),
            },
            then_branch: Box::new(Stmt::Print {
                keyword: none_tkn(TokenKind::Print),
                expression: Expr::Variable {
                    name: identifier_tkn("b".to_string()),
                },
            }),
            else_branch: Some(Box::new(Stmt::Print {
                keyword: none_tkn(TokenKind::Print),
                expression: Expr::Variable {
                    name: identifier_tkn("c".to_string()),
                },
            })),
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn var_declaration() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::Var),
            identifier_tkn("initialized".to_string()),
            none_tkn(TokenKind::Equal),
            number_tkn(3.0),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Var {
            name: identifier_tkn("initialized".to_string()),
            initializer: Some(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        }];

        assert_eq!(parsed, expected);

        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::Var),
            identifier_tkn("uninitialized".to_string()),
            none_tkn(TokenKind::Semicolon),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Var {
            name: identifier_tkn("uninitialized".to_string()),
            initializer: None,
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn function() {
        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::Fun),
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::LeftParen),
            identifier_tkn("b".to_string()),
            none_tkn(TokenKind::Comma),
            identifier_tkn("c".to_string()),
            none_tkn(TokenKind::Comma),
            identifier_tkn("d".to_string()),
            none_tkn(TokenKind::RightParen),
            none_tkn(TokenKind::LeftBrace),
            none_tkn(TokenKind::RightBrace),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Function {
            name: identifier_tkn("a".to_string()),
            params: vec![
                identifier_tkn("b".to_string()),
                identifier_tkn("c".to_string()),
                identifier_tkn("d".to_string()),
            ],
            body: vec![],
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn class() {
        let parsed = Parser::parse(vec![
            // Class `A`.
            none_tkn(TokenKind::Class),
            identifier_tkn("A".to_string()),
            none_tkn(TokenKind::LeftBrace),
            // Method `a() {}`
            identifier_tkn("a".to_string()),
            none_tkn(TokenKind::LeftParen),
            none_tkn(TokenKind::RightParen),
            none_tkn(TokenKind::LeftBrace),
            none_tkn(TokenKind::RightBrace),
            // Closing class `A`
            none_tkn(TokenKind::RightBrace),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Class {
            name: identifier_tkn("A".to_string()),
            methods: vec![Stmt::Function {
                name: identifier_tkn("a".to_string()),
                params: vec![],
                body: vec![],
            }],
            superclass: None,
        }];

        assert_eq!(parsed, expected);

        let parsed = Parser::parse(vec![
            none_tkn(TokenKind::Class),
            identifier_tkn("A".to_string()),
            none_tkn(TokenKind::Less),
            identifier_tkn("Z".to_string()),
            none_tkn(TokenKind::LeftBrace),
            none_tkn(TokenKind::RightBrace),
            none_tkn(TokenKind::Eof),
        ])
        .unwrap();
        let expected = vec![Stmt::Class {
            name: identifier_tkn("A".to_string()),
            methods: vec![],
            superclass: Some(Expr::Variable {
                name: identifier_tkn("Z".to_string()),
            }),
        }];

        assert_eq!(parsed, expected);
    }
}
