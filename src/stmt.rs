use std::{cell::RefCell, collections::HashMap, io::Write, ops::Deref, rc::Rc};

use crate::{
    callable::{Callable, Class, Constructor, Function, Method},
    environment::Environment,
    expr::Expr,
    interpreter::{InterpreterError, InterpreterErrorKind},
    token::Token,
    value::Value,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Var {
        name: Token,
        initializer: Option<Expr>,
    },
    Print {
        keyword: Token,
        expression: Expr,
    },
    Expression {
        expression: Expr,
    },
    Block {
        statements: Vec<Stmt>,
    },
    If {
        condition: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
    },
    While {
        condition: Expr,
        body: Box<Stmt>,
    },
    Function {
        name: Token,
        params: Vec<Token>,
        body: Vec<Stmt>,
    },
    Return {
        keyword: Token,
        value: Option<Expr>,
    },
    Class {
        name: Token,
        methods: Vec<Stmt>,
        superclass: Option<Expr>,
    },
}

#[derive(Debug, PartialEq)]
pub enum JumpValue {
    LiteralValue(Value),
    None,
}

#[derive(Debug, PartialEq)]
pub enum JumpKind {
    Return,
}

#[derive(Debug, PartialEq)]
pub struct Jump {
    pub kind: JumpKind,
    pub value: JumpValue,
}

impl Stmt {
    pub fn interpret<W>(
        &self,
        environment: Rc<RefCell<Environment>>,
        output: &mut W,
    ) -> Result<Option<Jump>, InterpreterError>
    where
        W: Write,
    {
        match self {
            Stmt::Var { name, initializer } => {
                let var_name = name.unwrap_to_identifier();
                let var_value = match initializer {
                    Some(expr) => expr.interpret(Rc::clone(&environment), output)?,
                    None => Value::Nil,
                };

                environment.borrow_mut().define(var_name, var_value);

                Ok(None)
            }
            Stmt::Print {
                keyword,
                expression,
            } => {
                let value = expression.interpret(environment, output)?;
                let formatted = format!("{value}\n");

                match output.write_all(formatted.as_bytes()) {
                    Ok(_) => Ok(None),
                    Err(_) => Err(InterpreterError {
                        pos: keyword.pos,
                        kind: InterpreterErrorKind::PrintError,
                        what: format!("Print operation could not be completed"),
                    }),
                }
            }
            Stmt::Expression { expression } => {
                expression.interpret(environment, output)?;

                Ok(None)
            }
            Stmt::Block { statements } => {
                let environment = Rc::new(RefCell::new(Environment::from(environment)));

                for stmt in statements {
                    match stmt.interpret(Rc::clone(&environment), output)? {
                        Some(jump) => {
                            return Ok(Some(jump));
                        }
                        None => {
                            continue;
                        }
                    }
                }

                Ok(None)
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => match condition.interpret(Rc::clone(&environment), output) {
                Ok(value) if value.is_truthy() => then_branch.interpret(environment, output),
                Ok(_) => {
                    if let Some(else_branch) = else_branch {
                        else_branch.interpret(environment, output)
                    } else {
                        Ok(None)
                    }
                }
                Err(e) => Err(e),
            },
            Stmt::While { condition, body } => {
                loop {
                    match condition.interpret(Rc::clone(&environment), output) {
                        Ok(value) => {
                            if value.is_truthy() {
                                // TODO introduce break
                                match body.interpret(Rc::clone(&environment), output)? {
                                    Some(jump) => {
                                        return Ok(Some(jump));
                                    }
                                    None => {
                                        continue;
                                    }
                                }
                            } else {
                                break;
                            }
                        }
                        Err(e) => {
                            return Err(e);
                        }
                    }
                }

                Ok(None)
            }
            Stmt::Function { name, params, body } => {
                let function_name = name.unwrap_to_identifier();

                let params: Vec<String> = params
                    .iter()
                    .map(|token| token.unwrap_to_identifier())
                    .collect();

                let body = body.to_vec();

                let decl_env = Environment::snapshot_from(environment.borrow().deref());
                let decl_env = Rc::new(RefCell::new(decl_env));

                let function = Function::new(function_name.clone(), params, body, decl_env);
                let callable = Callable::Function(function);

                environment
                    .borrow_mut()
                    .define(function_name, Value::Callable(callable));

                Ok(None)
            }
            Stmt::Return { value, .. } => {
                let Some(value) = value else {
                    let none_return_value = Jump {
                        kind: JumpKind::Return,
                        value: JumpValue::None,
                    };

                    return Ok(Some(none_return_value));
                };

                value.interpret(environment, output).map(|value| {
                    Some(Jump {
                        kind: JumpKind::Return,
                        value: JumpValue::LiteralValue(value),
                    })
                })
            }
            Stmt::Class {
                name,
                methods,
                superclass,
            } => {
                let class_name = name.unwrap_to_identifier();

                let decl_env = Environment::snapshot_from(environment.borrow().deref());
                let decl_env = Rc::new(RefCell::new(decl_env));

                let mut methods_iter = methods.iter();

                let mut methods: HashMap<String, Method> = HashMap::new();
                let mut constructor: Option<Constructor> = None;

                while let Some(stmt) = methods_iter.next() {
                    let Stmt::Function { name, params, body } = stmt else {
                        panic!("Method statement should be a Function statement")
                    };

                    let method_name: String = name.unwrap_to_identifier();

                    let params: Vec<String> = params
                        .iter()
                        .map(|token| token.unwrap_to_identifier())
                        .collect();

                    let body = body.clone();

                    let decl_env = Rc::clone(&decl_env);

                    let function = Function::new(method_name.clone(), params, body, decl_env);

                    match &method_name[..] {
                        "init" => {
                            constructor.replace(Constructor::new(function));
                        }
                        _ => {
                            methods.insert(method_name, Method::new(function));
                        }
                    }
                }

                let superclass = match superclass {
                    Some(expr) => {
                        let class = expr.interpret(Rc::clone(&environment), output)?;

                        let Value::Callable(Callable::Class(class)) = class else {
                            return Err(InterpreterError {
                                pos: name.pos,
                                kind: InterpreterErrorKind::CannotExtendValue,
                                what: format!(
                                    "Class \"{}\" cannot be extended with \"{class}\" because it is not a class value",
                                    name.unwrap_to_identifier_ref()
                                ),
                            });
                        };

                        Some(Box::new(class))
                    }
                    None => None,
                };

                let class = Class::new(class_name.clone(), methods, constructor, superclass);
                let callable = Callable::Class(class);

                environment
                    .borrow_mut()
                    .define(class_name, Value::Callable(callable));

                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Literal;
    use crate::token::TokenKind;
    use crate::token::TokenValue;

    #[test]
    fn var() {
        let stmt = Stmt::Var {
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("abc".to_string()),
            },
            initializer: Some(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));

        stmt.interpret(Rc::clone(&env), &mut Vec::<u8>::new())
            .unwrap();

        assert_eq!(Value::Number(3.0), env.borrow().get("abc").unwrap());
    }

    #[test]
    fn return_stmt() {
        let stmt = Stmt::Return {
            keyword: Token {
                pos: 0,
                kind: TokenKind::Return,
                value: TokenValue::None,
            },
            value: Some(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));

        let jump = stmt.interpret(env, &mut Vec::<u8>::new()).unwrap().unwrap();
        let expected = Jump {
            kind: JumpKind::Return,
            value: JumpValue::LiteralValue(Value::Number(3.0)),
        };

        assert_eq!(jump, expected);
    }

    #[test]
    fn print() {
        let stmt = Stmt::Print {
            keyword: Token {
                pos: 0,
                kind: TokenKind::Print,
                value: TokenValue::None,
            },
            expression: Expr::Literal {
                literal: Literal::Number(3.0),
            },
        };

        let env = Rc::new(RefCell::new(Environment::init()));

        let mut output = Vec::<u8>::new();

        stmt.interpret(env, &mut output).unwrap();

        let printed = str::from_utf8(&output).unwrap();
        let expected = "3\n";

        assert_eq!(printed, expected);
    }

    #[test]
    fn block() {
        let statements = vec![
            Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            },
            Stmt::Return {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Return,
                    value: TokenValue::None,
                },
                value: Some(Expr::Literal {
                    literal: Literal::Number(3.0),
                }),
            },
            Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            },
        ];

        let stmt = Stmt::Block { statements };

        let env = Rc::new(RefCell::new(Environment::init()));

        let mut output = Vec::<u8>::new();

        let jump = stmt
            .interpret(Rc::clone(&env), &mut output)
            .unwrap()
            .unwrap();
        let printed = str::from_utf8(&output).unwrap();

        let expected_jump = Jump {
            kind: JumpKind::Return,
            value: JumpValue::LiteralValue(Value::Number(3.0)),
        };
        let expected_printed = "3\n";

        assert_eq!(jump, expected_jump);
        assert_eq!(printed, expected_printed);
        assert_eq!(Rc::strong_count(&env), 1);
    }

    #[test]
    fn if_stmt() {
        let if_true_stmt = Stmt::If {
            condition: Expr::Literal {
                literal: Literal::True,
            },
            then_branch: Box::new(Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }),
            else_branch: None,
        };

        let env = Rc::new(RefCell::new(Environment::init()));

        let mut output = Vec::<u8>::new();

        if_true_stmt.interpret(env, &mut output).unwrap();

        let printed = str::from_utf8(&output).unwrap();
        let expected = "3\n";

        assert_eq!(printed, expected);

        let if_false_stmt = Stmt::If {
            condition: Expr::Literal {
                literal: Literal::False,
            },
            then_branch: Box::new(Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }),
            else_branch: None,
        };

        let env = Rc::new(RefCell::new(Environment::init()));

        let mut output = Vec::<u8>::new();

        if_false_stmt.interpret(env, &mut output).unwrap();

        let printed = str::from_utf8(&output).unwrap();
        let expected = "";

        assert_eq!(printed, expected);

        let else_stmt = Stmt::If {
            condition: Expr::Literal {
                literal: Literal::False,
            },
            then_branch: Box::new(Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::String("should_not_be_printed".to_string()),
                },
            }),
            else_branch: Some(Box::new(Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            })),
        };

        let env = Rc::new(RefCell::new(Environment::init()));

        let mut output = Vec::<u8>::new();

        else_stmt.interpret(env, &mut output).unwrap();

        let printed = str::from_utf8(&output).unwrap();
        let expected = "3\n";

        assert_eq!(printed, expected);
    }

    #[test]
    fn function() {
        let stmt = Stmt::Function {
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("test_fn".to_string()),
            },
            params: vec![Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("test_param".to_string()),
            }],
            body: vec![Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }],
        };

        let mut env = Environment::init();
        env.define("test_decl_env".to_string(), Value::True);

        let env = Rc::new(RefCell::new(env));

        // Define `expected_decl_env` here and not after `stmt.interpret`.
        // The call to `stmt.interpret` will add the function to the environment,
        // which happens after the real declaration environment is defined.
        let expected_decl_env = Environment::snapshot_from(env.borrow().deref());
        let expected_decl_env = Rc::new(RefCell::new(expected_decl_env));

        stmt.interpret(Rc::clone(&env), &mut Vec::<u8>::new())
            .unwrap();

        let function = env.borrow().get("test_fn").unwrap();

        let Value::Callable(Callable::Function(function)) = function else {
            panic!("should have been stored as a callable function value");
        };

        let expected_name = "test_fn".to_string();
        let expected_params = vec!["test_param".to_string()];
        let expected_body = vec![Stmt::Print {
            keyword: Token {
                pos: 0,
                kind: TokenKind::Print,
                value: TokenValue::None,
            },
            expression: Expr::Literal {
                literal: Literal::Number(3.0),
            },
        }];

        let expected_function = Function::new(
            expected_name,
            expected_params,
            expected_body,
            expected_decl_env,
        );

        assert_eq!(function, expected_function);
    }

    #[test]
    fn while_stmt() {
        let while_false_stmt = Stmt::While {
            condition: Expr::Literal {
                literal: Literal::False,
            },
            body: Box::new(Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let mut output = Vec::<u8>::new();

        while_false_stmt.interpret(env, &mut output).unwrap();

        let printed = str::from_utf8(&output).unwrap();
        let expected = "";

        assert_eq!(printed, expected);

        let block_stmt = Stmt::Block {
            statements: vec![
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Literal {
                        literal: Literal::Number(3.0),
                    },
                },
                Stmt::Return {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Return,
                        value: TokenValue::None,
                    },
                    value: Some(Expr::Literal {
                        literal: Literal::Number(3.0),
                    }),
                },
            ],
        };

        let while_true_stmt = Stmt::While {
            condition: Expr::Literal {
                literal: Literal::True,
            },
            body: Box::new(block_stmt),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let mut output = Vec::<u8>::new();

        let jump = while_true_stmt
            .interpret(env, &mut output)
            .unwrap()
            .unwrap();
        let expected_jump = Jump {
            kind: JumpKind::Return,
            value: JumpValue::LiteralValue(Value::Number(3.0)),
        };

        assert_eq!(jump, expected_jump);

        let printed = str::from_utf8(&output).unwrap();
        let expected_printed = "3\n";

        assert_eq!(printed, expected_printed);
    }

    #[test]
    fn class() {
        let stmt = Stmt::Class {
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("TestClass".to_string()),
            },
            methods: vec![
                Stmt::Function {
                    name: Token {
                        pos: 0,
                        kind: TokenKind::Identifier,
                        value: TokenValue::Identifier("init".to_string()),
                    },
                    params: vec![],
                    body: vec![],
                },
                Stmt::Function {
                    name: Token {
                        pos: 0,
                        kind: TokenKind::Identifier,
                        value: TokenValue::Identifier("testMethod".to_string()),
                    },
                    params: vec![],
                    body: vec![],
                },
            ],
            superclass: None,
        };

        let mut env = Environment::init();
        env.define("test_decl_env".to_string(), Value::True);

        let env = Rc::new(RefCell::new(env));

        // Define `expected_decl_env` here and not after `stmt.interpret`.
        // The call to `stmt.interpret` will add the class to the environment,
        // which happens after the real declaration environment is defined.
        let expected_decl_env = Environment::snapshot_from(env.borrow().deref());
        let expected_decl_env = Rc::new(RefCell::new(expected_decl_env));

        stmt.interpret(Rc::clone(&env), &mut Vec::<u8>::new())
            .unwrap();

        let class = env.borrow().get("TestClass").unwrap();

        let Value::Callable(Callable::Class(class)) = class else {
            panic!("should have been stored as a callable class value");
        };

        let expected_name = "TestClass".to_string();
        let expected_methods = HashMap::from([(
            "testMethod".to_string(),
            Method::new(Function::new(
                "testMethod".to_string(),
                vec![],
                vec![],
                Rc::clone(&expected_decl_env),
            )),
        )]);
        let expected_constructor = Some(Constructor::new(Function::new(
            "init".to_string(),
            vec![],
            vec![],
            Rc::clone(&expected_decl_env),
        )));
        let expected_superclass = None;

        let expected_class = Class::new(
            expected_name,
            expected_methods,
            expected_constructor,
            expected_superclass,
        );

        assert_eq!(class, expected_class);

        let stmt = Stmt::Class {
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("TestSubclass".to_string()),
            },
            methods: vec![],
            superclass: Some(Expr::Variable {
                name: Token {
                    pos: 0,
                    kind: TokenKind::Identifier,
                    value: TokenValue::Identifier("TestClass".to_string()),
                },
            }),
        };

        stmt.interpret(Rc::clone(&env), &mut Vec::<u8>::new())
            .unwrap();

        let subclass = env.borrow().get("TestSubclass").unwrap();

        let Value::Callable(Callable::Class(subclass)) = subclass else {
            panic!("should have been stored as a callable class value");
        };

        let expected_name = "TestSubclass".to_string();
        let expected_methods = HashMap::new();
        let expected_constructor = None;
        let expected_superclass = Some(Box::new(expected_class));

        let expected_subclass = Class::new(
            expected_name,
            expected_methods,
            expected_constructor,
            expected_superclass,
        );

        assert_eq!(subclass, expected_subclass);
    }

    #[test]
    fn expression() {
        let stmt = Stmt::Expression {
            expression: Expr::Assign {
                name: Token {
                    pos: 0,
                    kind: TokenKind::Identifier,
                    value: TokenValue::Identifier("abc".to_string()),
                },
                value: Box::new(Expr::Literal {
                    literal: Literal::Number(3.0),
                }),
            },
        };

        let mut env = Environment::init();
        env.define("abc".to_string(), Value::Nil);

        let env = Rc::new(RefCell::new(env));

        stmt.interpret(Rc::clone(&env), &mut Vec::<u8>::new())
            .unwrap();

        let new_value = env.borrow().get("abc").unwrap();
        let expected_new_value = Value::Number(3.0);

        assert_eq!(new_value, expected_new_value);
    }
}
