use std::{cell::RefCell, io::Write, rc::Rc};

use crate::{
    environment::Environment,
    interpreter::{InterpreterError, InterpreterErrorKind},
    token::{Token, TokenKind},
    value::Value,
};

// Using `Literal` and not directly `Value`,
// because `Value` can hold `Callable`, which is way heavier.
// It is a small inconvenience, but the size of `Expr` gets reduced to more than half of its original size.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Nil,
    True,
    False,
    Number(f64),
    String(String),
}

impl Literal {
    fn map_to_value(&self) -> Value {
        match self {
            Literal::Nil => Value::Nil,
            Literal::True => Value::True,
            Literal::False => Value::False,
            Literal::Number(number) => Value::Number(*number),
            Literal::String(string) => Value::String(string.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Literal {
        literal: Literal,
    },
    Unary {
        operator: Token,
        rhs: Box<Expr>,
    },
    Binary {
        lhs: Box<Expr>,
        operator: Token,
        rhs: Box<Expr>,
    },
    Grouping {
        expr: Box<Expr>,
    },
    Variable {
        name: Token,
    },
    Assign {
        name: Token,
        value: Box<Expr>,
    },
    Logical {
        lhs: Box<Expr>,
        operator: Token,
        rhs: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        right_paren: Token,
        arguments: Vec<Expr>,
    },
    Get {
        object: Box<Expr>,
        name: Token,
    },
    Set {
        object: Box<Expr>,
        name: Token,
        value: Box<Expr>,
    },
    This {
        keyword: Token,
    },
    Super {
        keyword: Token,
        method_name_or_ctor: Token,
    },
}

impl Expr {
    pub fn interpret<W>(
        &self,
        environment: Rc<RefCell<Environment>>,
        output: &mut W,
    ) -> Result<Value, InterpreterError>
    where
        W: Write,
    {
        match self {
            Expr::Grouping { expr } => expr.interpret(environment, output),
            Expr::Literal { literal } => Ok(literal.map_to_value()),
            Expr::Unary { operator, rhs } => {
                let value = rhs.interpret(environment, output)?;

                match operator.kind {
                    TokenKind::Minus => match value {
                        Value::Number(n) => Ok(Value::Number(-n)),
                        _ => Err(InterpreterError {
                            pos: operator.pos,
                            kind: InterpreterErrorKind::MinusPrecedesNumbers,
                            what: format!(
                                "Minus sign can only precede numbers, but it is preceding \"{value}\""
                            ),
                        }),
                    },
                    TokenKind::Bang => {
                        if value.is_truthy() {
                            Ok(Value::False)
                        } else {
                            Ok(Value::True)
                        }
                    }
                    _ => panic!(
                        "Unary expression should have been built only with minus and bang operators"
                    ),
                }
            }
            Expr::Binary { lhs, operator, rhs } => {
                let l_value = lhs.interpret(Rc::clone(&environment), output)?;
                let r_value = rhs.interpret(Rc::clone(&environment), output)?;

                let as_numbers = || -> Result<(f64, f64), InterpreterError> {
                    match (&l_value, &r_value) {
                        (&Value::Number(l_n), &Value::Number(r_n)) => Ok((l_n, r_n)),
                        _ => Err(InterpreterError {
                            pos: operator.pos,
                            kind: InterpreterErrorKind::LeftAndRightNotNumbers,
                            what: format!(
                                "Expected left and right hand sides to be numbers (left: \"{l_value}\", right: \"(r_value)\")"
                            ),
                        }),
                    }
                };

                match operator.kind {
                    TokenKind::BangEqual => match l_value != r_value {
                        true => Ok(Value::True),
                        false => Ok(Value::False),
                    },
                    TokenKind::EqualEqual => match l_value == r_value {
                        true => Ok(Value::True),
                        false => Ok(Value::False),
                    },
                    TokenKind::Greater => {
                        let (l_n, r_n) = as_numbers()?;

                        match l_n > r_n {
                            true => Ok(Value::True),
                            false => Ok(Value::False),
                        }
                    }
                    TokenKind::GreaterEqual => {
                        let (l_n, r_n) = as_numbers()?;

                        match l_n >= r_n {
                            true => Ok(Value::True),
                            false => Ok(Value::False),
                        }
                    }
                    TokenKind::Less => {
                        let (l_n, r_n) = as_numbers()?;

                        match l_n < r_n {
                            true => Ok(Value::True),
                            false => Ok(Value::False),
                        }
                    }
                    TokenKind::LessEqual => {
                        let (l_n, r_n) = as_numbers()?;

                        match l_n <= r_n {
                            true => Ok(Value::True),
                            false => Ok(Value::False),
                        }
                    }
                    TokenKind::Minus => {
                        let (l_n, r_n) = as_numbers()?;

                        Ok(Value::Number(l_n - r_n))
                    }
                    TokenKind::Plus => match (l_value, r_value) {
                        (Value::Number(l_n), Value::Number(r_n)) => Ok(Value::Number(l_n + r_n)),
                        (Value::String(l_s), Value::String(r_s)) => Ok(Value::String(l_s + &r_s)),
                        (l_value, r_value) => Err(InterpreterError {
                            pos: operator.pos,
                            kind: InterpreterErrorKind::AdditionExpectsNumbersOrStrings,
                            what: format!(
                                "Addition can only be performed with numbers or strings (left: \"{l_value}\", right: \"{r_value}\")"
                            ),
                        }),
                    },
                    TokenKind::Slash => {
                        let (l_n, r_n) = as_numbers()?;

                        Ok(Value::Number(l_n / r_n))
                    }
                    TokenKind::Star => {
                        let (l_n, r_n) = as_numbers()?;

                        Ok(Value::Number(l_n * r_n))
                    }

                    _ => panic!(
                        "Binary expression should have been built only with star, slash, plus, minus, less, less equal, greater, greater equal, bang equal and equal equal operators"
                    ),
                }
            }
            Expr::Variable { name } => {
                let var_name = name.unwrap_to_identifier_ref();

                match environment.borrow().get(var_name) {
                    Some(var_value) => Ok(var_value),
                    None => Err(InterpreterError {
                        pos: name.pos,
                        kind: InterpreterErrorKind::UndefinedVariableReading,
                        what: format!("Trying to read undefined variable \"{var_name}\""),
                    }),
                }
            }
            Expr::Assign { name, value } => {
                let var_name = name.unwrap_to_identifier_ref();
                let var_value = value.interpret(Rc::clone(&environment), output)?;

                match environment.borrow().assign(var_name, var_value.clone()) {
                    Ok(_) => Ok(var_value), // We had to clone it, otherwise we cannot return it
                    Err(msg) => Err(InterpreterError {
                        pos: name.pos,
                        kind: InterpreterErrorKind::UndefinedVariableAssignment,
                        what: msg,
                    }),
                }
            }
            Expr::Logical { lhs, operator, rhs } => match operator.kind {
                TokenKind::Or => {
                    let l_value = lhs.interpret(Rc::clone(&environment), output)?;

                    if l_value.is_truthy() {
                        Ok(l_value)
                    } else {
                        let r_value = rhs.interpret(environment, output)?;
                        Ok(r_value)
                    }
                }
                TokenKind::And => {
                    let l_value = lhs.interpret(Rc::clone(&environment), output)?;

                    if l_value.is_truthy() {
                        let r_value = rhs.interpret(environment, output)?;
                        Ok(r_value)
                    } else {
                        Ok(l_value)
                    }
                }
                _ => panic!(
                    "Logical expression should have been built only with OR or AND operators"
                ),
            },
            Expr::Call {
                callee,
                right_paren,
                arguments: expr_args,
            } => {
                let callee = callee.interpret(Rc::clone(&environment), output)?;

                let mut val_args: Vec<Value> = Vec::with_capacity(expr_args.len());

                for expr_arg in expr_args.iter() {
                    let val_arg = expr_arg.interpret(Rc::clone(&environment), output)?;

                    val_args.push(val_arg);
                }

                match callee {
                    Value::Callable(callable) => callable.call(val_args, output, right_paren),
                    _ => Err(InterpreterError {
                        pos: right_paren.pos,
                        kind: InterpreterErrorKind::CalleeNotCallable,
                        what: format!("Callee \"{callee}\" is not callable"),
                    }),
                }
            }
            Expr::Get { object, name } => {
                let object = object.interpret(environment, output)?;
                let property_name = name.unwrap_to_identifier_ref();
                match object {
                    Value::Instance(instance) => {
                        instance
                            .get_property(property_name)
                            .ok_or_else(|| InterpreterError {
                                pos: name.pos,
                                kind: InterpreterErrorKind::UndefinedPropertyReading,
                                what: format!("Trying to read undefined property \"{property_name}\" from instance \"{instance}\""),
                            })
                    }
                    _ => Err(InterpreterError {
                        // Technically the problem is not exactly here but before,
                        // because the object is not an instance.
                        // Nonetheless, the property access itself is what triggers the error.
                        pos: name.pos,
                        kind: InterpreterErrorKind::NotAnInstance,
                        what: format!("Cannot get property \"{property_name}\" from \"{object}\"",),
                    }),
                }
            }
            Expr::Set {
                object,
                name,
                value,
            } => {
                let object = object.interpret(Rc::clone(&environment), output)?;
                let field_name = name.unwrap_to_identifier();

                match object {
                    Value::Instance(mut instance) => {
                        let field_value = value.interpret(environment, output)?;

                        instance.set_field(field_name, field_value.clone());

                        Ok(field_value) // We had to clone it, otherwise we cannot return it
                    }
                    _ => Err(InterpreterError {
                        // Technically the problem is not exactly here but before,
                        // because the object is not an instance.
                        // Nonetheless, the field setting itself is what triggers the error.
                        pos: name.pos,
                        kind: InterpreterErrorKind::NotAnInstance,
                        what: format!("Cannot set field \"{field_name}\" on \"{object}\""),
                    }),
                }
            }
            Expr::This { keyword } => match environment.borrow().get("this") {
                Some(instance) => Ok(instance),
                None => Err(InterpreterError {
                    pos: keyword.pos,
                    kind: InterpreterErrorKind::ThisOutsideInstance,
                    what: format!("Can't use \"this\" outside of a class instance"),
                }),
            },
            Expr::Super {
                keyword,
                method_name_or_ctor,
            } => match environment.borrow().get("this") {
                Some(Value::Instance(instance)) => {
                    if !instance.class.has_superclass() {
                        return Err(InterpreterError {
                            pos: keyword.pos,
                            kind: InterpreterErrorKind::ClassHasNoSuperclass,
                            what: format!("Class \"{}\" has no superclass", instance.class),
                        });
                    }

                    let method_name_or_ctor = method_name_or_ctor.unwrap_to_identifier_ref();

                    instance
                        .get_super(method_name_or_ctor)
                        .ok_or_else(|| InterpreterError {
                            pos: keyword.pos,
                            kind: InterpreterErrorKind::UndefinedPropertyReading,
                            what: format!("Trying to read undefined property \"{method_name_or_ctor}\" from instance \"{instance}\""),
                        })
                }
                _ => Err(InterpreterError {
                    pos: keyword.pos,
                    kind: InterpreterErrorKind::SuperOutsideInstance,
                    what: format!("Can't use \"super\" outside of a class instance"),
                }),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use crate::{
        callable::{Callable, Class, Function, Instance, Method},
        stmt::Stmt,
        token::TokenValue,
    };

    use super::*;

    fn build_test_callable() -> Callable {
        let function = Function::new(
            "testFunction".to_string(),
            vec!["testParam".to_string()],
            vec![Stmt::Return {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Return,
                    value: TokenValue::None,
                },
                value: Some(Expr::Variable {
                    name: Token {
                        pos: 0,
                        kind: TokenKind::Identifier,
                        value: TokenValue::Identifier("testParam".to_string()),
                    },
                }),
            }],
            Rc::new(RefCell::new(Environment::init())),
        );

        Callable::Function(function)
    }

    fn build_test_instance() -> Instance {
        let super_class = Class::new(
            "TestSuperclass".to_string(),
            HashMap::from([(
                "testSuperMethod".to_string(),
                Method::new(Function::new(
                    "testSuperMethod".to_string(),
                    vec![],
                    vec![],
                    Rc::new(RefCell::new(Environment::init())),
                )),
            )]),
            None,
            None,
        );

        let class = Class::new(
            "TestClass".to_string(),
            HashMap::new(),
            None,
            Some(Box::new(super_class)),
        );

        Instance::new(Rc::new(class))
    }

    #[test]
    fn grouping() {
        let expr = Expr::Grouping {
            expr: Box::new(Expr::Literal {
                literal: Literal::String("a".to_string()),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::String("a".to_string());

        assert_eq!(value, expected);
    }

    #[test]
    fn literal() {
        let expr = Expr::Literal {
            literal: Literal::String("a".to_string()),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::String("a".to_string());

        assert_eq!(value, expected);
    }

    #[test]
    fn unary() {
        let expr = Expr::Unary {
            operator: Token {
                pos: 0,
                kind: TokenKind::Minus,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
        };
        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(-1.0);

        assert_eq!(value, expected);

        let expr = Expr::Unary {
            operator: Token {
                pos: 0,
                kind: TokenKind::Bang,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
        };
        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::False;

        assert_eq!(value, expected);

        let expr = Expr::Unary {
            operator: Token {
                pos: 0,
                kind: TokenKind::Bang,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Nil,
            }),
        };
        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);
    }

    #[test]
    fn binary() {
        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::BangEqual,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::EqualEqual,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Greater,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::False;

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::GreaterEqual,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Less,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::LessEqual,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(12.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Minus,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(9.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(12.0 - 9.0);

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Plus,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(2.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(1.0 + 2.0);

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Slash,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0 / 1.0);

        assert_eq!(value, expected);

        let expr = Expr::Binary {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Number(1.0),
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Star,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(1.0 * 3.0);

        assert_eq!(value, expected);
    }

    #[test]
    fn variable() {
        let expr = Expr::Variable {
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("abc".to_string()),
            },
        };

        let mut env = Environment::init();
        env.define("abc".to_string(), Value::True);

        let env = Rc::new(RefCell::new(env));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);
    }

    #[test]
    fn assign() {
        let expr = Expr::Assign {
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("abc".to_string()),
            },
            value: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let mut env = Environment::init();
        env.define("abc".to_string(), Value::Nil);

        let env = Rc::new(RefCell::new(env));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);
    }

    #[test]
    fn logical() {
        let expr = Expr::Logical {
            lhs: Box::new(Expr::Literal {
                literal: Literal::False,
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Or,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);

        let expr = Expr::Logical {
            lhs: Box::new(Expr::Literal {
                literal: Literal::True,
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::Or,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::True;

        assert_eq!(value, expected);

        let expr = Expr::Logical {
            lhs: Box::new(Expr::Literal {
                literal: Literal::True,
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::And,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);

        let expr = Expr::Logical {
            lhs: Box::new(Expr::Literal {
                literal: Literal::Nil,
            }),
            operator: Token {
                pos: 0,
                kind: TokenKind::And,
                value: TokenValue::None,
            },
            rhs: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let env = Rc::new(RefCell::new(Environment::init()));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Nil;

        assert_eq!(value, expected);
    }

    #[test]
    fn call() {
        let expr = Expr::Call {
            callee: Box::new(Expr::Variable {
                name: Token {
                    pos: 0,
                    kind: TokenKind::Identifier,
                    value: TokenValue::Identifier("testFunction".to_string()),
                },
            }),
            right_paren: Token {
                pos: 0,
                kind: TokenKind::RightParen,
                value: TokenValue::None,
            },
            arguments: vec![Expr::Literal {
                literal: Literal::Number(3.0),
            }],
        };

        let callable = build_test_callable();

        let mut env = Environment::init();
        env.define("testFunction".to_string(), Value::Callable(callable));

        let env = Rc::new(RefCell::new(env));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);
    }

    #[test]
    fn get() {
        let expr = Expr::Get {
            object: Box::new(Expr::This {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::This,
                    value: TokenValue::None,
                },
            }),
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("abc".to_string()),
            },
        };

        let mut instance = build_test_instance();
        instance.set_field("abc".to_string(), Value::Number(3.0));

        let mut env = Environment::init();
        env.define("this".to_string(), Value::Instance(instance));

        let env = Rc::new(RefCell::new(env));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);
    }

    #[test]
    fn set() {
        let expr = Expr::Set {
            object: Box::new(Expr::This {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::This,
                    value: TokenValue::None,
                },
            }),
            name: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("abc".to_string()),
            },
            value: Box::new(Expr::Literal {
                literal: Literal::Number(3.0),
            }),
        };

        let instance = build_test_instance();

        let mut env = Environment::init();
        env.define("this".to_string(), Value::Instance(instance));

        let env = Rc::new(RefCell::new(env));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);
    }

    #[test]
    fn this() {
        let expr = Expr::This {
            keyword: Token {
                pos: 0,
                kind: TokenKind::This,
                value: TokenValue::None,
            },
        };

        let mut env = Environment::init();
        // It does not matter if the value is a real instance, for the purposes of this test.
        // Actual bindings rely on the Callable implementation, which must be tested separately.
        env.define("this".to_string(), Value::Number(3.0));

        let env = Rc::new(RefCell::new(env));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);
    }

    #[test]
    fn super_expr() {
        let expr = Expr::Super {
            keyword: Token {
                pos: 0,
                kind: TokenKind::Super,
                value: TokenValue::None,
            },
            method_name_or_ctor: Token {
                pos: 0,
                kind: TokenKind::Identifier,
                value: TokenValue::Identifier("testSuperMethod".to_string()),
            },
        };

        // In here we actually need to define a proper Instance to test effectively super expressions.
        let instance = build_test_instance();
        let expected = instance.get_super("testSuperMethod").unwrap();

        let mut env = Environment::init();
        env.define("this".to_string(), Value::Instance(instance));
        let env = Rc::new(RefCell::new(env));
        let value = expr.interpret(env, &mut Vec::<u8>::new()).unwrap();

        assert_eq!(value, expected);
    }
}
