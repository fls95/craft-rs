use std::{
    cell::RefCell,
    collections::HashMap,
    fmt::{self, Debug},
    io::Write,
    ops::Deref,
    rc::Rc,
};

use crate::{
    environment::Environment,
    interpreter::{InterpreterError, InterpreterErrorKind},
    stmt::{Jump, JumpKind, JumpValue, Stmt},
    token::Token,
    value::Value,
};

type Binding = (String, Value);

trait Bind {
    // Bind has to generate a clone of itself,
    // we never modify the reference we pass, but its clone.
    fn bind(&self, bindings: HashMap<String, Value>) -> Self;
}

trait Bindable {
    fn get_binding(&self) -> Binding;
}

trait Wrap {
    fn wrap(self) -> Value;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    name: String,
    methods: HashMap<String, Method>,
    constructor: Option<Constructor>,
    superclass: Option<Box<Class>>,
}

impl Class {
    pub fn new(
        name: String,
        methods: HashMap<String, Method>,
        constructor: Option<Constructor>,
        superclass: Option<Box<Class>>,
    ) -> Self {
        Self {
            name,
            methods,
            constructor,
            superclass,
        }
    }

    pub fn has_superclass(&self) -> bool {
        self.superclass.is_some()
    }

    fn get_method(&self, method_name: &str) -> Option<&Method> {
        self.methods.get(method_name)
    }

    fn get_constructor(&self) -> Option<&Constructor> {
        self.constructor.as_ref()
    }

    fn get_super_method(&self, method_name: &str) -> Option<(&Method, &Class)> {
        self.superclass.as_ref().and_then(|superclass| {
            superclass
                .get_method(method_name)
                .map(|method| (method, superclass.deref()))
                // It has to be recursive, to walk up all the inheritance chain.
                .or_else(|| superclass.get_super_method(method_name))
        })
    }

    fn get_super_constructor(&self) -> Option<(&Constructor, &Class)> {
        self.superclass.as_ref().and_then(|superclass| {
            superclass
                .get_constructor()
                .map(|constructor| (constructor, superclass.deref()))
                // It has to be recursive, to walk up all the inheritance chain.
                .or_else(|| superclass.get_super_constructor())
        })
    }
}

impl Bindable for Class {
    fn get_binding(&self) -> Binding {
        (self.name.clone(), self.clone().wrap())
    }
}

impl Wrap for Class {
    fn wrap(self) -> Value {
        let callable = Callable::Class(self);

        Value::Callable(callable)
    }
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Class {}]", self.name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    // Fields and methods, as reference-counting pointers,
    // because every time we clone the instance we do not want to deep clone any of them.
    pub class: Rc<Class>,
    fields: Rc<RefCell<HashMap<String, Value>>>,
}

impl Instance {
    pub fn new(class: Rc<Class>) -> Self {
        Self {
            class,
            fields: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    pub fn get_property(&self, property_name: &str) -> Option<Value> {
        self
            // Property, can be field.
            .get_field(property_name)
            // Or it can be a method or a constructor.
            .or_else(|| match property_name {
                "init" => self.get_constructor(),
                _ => self.get_method(property_name),
            })
    }

    pub fn get_super(&self, method_name_or_ctor: &str) -> Option<Value> {
        match method_name_or_ctor {
            "init" => self.get_super_constructor(),
            _ => self.get_super_method(method_name_or_ctor),
        }
    }

    fn get_field(&self, field_name: &str) -> Option<Value> {
        self.fields.borrow().get(field_name).cloned()
    }

    fn get_method(&self, method_name: &str) -> Option<Value> {
        self.class
            // Get method from class.
            .get_method(method_name)
            // Map it to a value.
            .map(|method| self.map_to_val(method, &self.class))
            // Or get it from superclass, if available.
            .or_else(|| self.get_super_method(method_name))
    }

    fn get_super_method(&self, method_name: &str) -> Option<Value> {
        self.class
            // Get method from superclass in the inheritance chain, if any.
            .get_super_method(method_name)
            // Map it to a value.
            .map(|(method, superclass)| self.map_to_val(method, superclass))
    }

    fn get_constructor(&self) -> Option<Value> {
        self.class
            // Get constructor from class.
            .get_constructor()
            // Map it to a value.
            .map(|constructor| self.map_to_val(constructor, &self.class))
            // Or get it from superclass, if available.
            .or_else(|| self.get_super_constructor())
    }

    fn get_super_constructor(&self) -> Option<Value> {
        self.class
            // Get constructor from superclass in the inheritance chain, if any.
            .get_super_constructor()
            // Map it to a value.
            .map(|(constructor, superclass)| self.map_to_val(constructor, superclass))
    }

    pub fn set_field(&mut self, field_name: String, field_value: Value) {
        self.fields.borrow_mut().insert(field_name, field_value);
    }

    fn build_bindings(&self, class: &Class) -> HashMap<String, Value> {
        HashMap::from([self.get_binding(), class.get_binding()])
    }

    fn map_to_val<T>(&self, mapee: &T, class: &Class) -> Value
    where
        T: Bind + Wrap,
    {
        let bindings = self.build_bindings(class);

        // Bind it and wrap it.
        mapee.bind(bindings).wrap()
    }
}

impl Bindable for Instance {
    fn get_binding(&self) -> Binding {
        ("this".to_string(), self.clone().wrap())
    }
}

impl Wrap for Instance {
    fn wrap(self) -> Value {
        Value::Instance(self)
    }
}

impl fmt::Display for Instance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Instance {}]", self.class.name)
    }
}

#[derive(Clone, PartialEq)]
pub struct Function {
    name: String,
    params: Vec<String>,
    body: Vec<Stmt>,
    decl_env: Rc<RefCell<Environment>>,
}

impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Function")
            .field("name", &self.name)
            .finish()
    }
}

impl Function {
    pub fn new(
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        decl_env: Rc<RefCell<Environment>>,
    ) -> Self {
        Self {
            name,
            params,
            body,
            decl_env,
        }
    }
}

impl Wrap for Function {
    fn wrap(self) -> Value {
        let callable = Callable::Function(self);

        Value::Callable(callable)
    }
}

impl fmt::Display for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Function {}]", self.name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    function: Function,
    bindings: HashMap<String, Value>,
}

impl Method {
    pub fn new(function: Function) -> Self {
        Self {
            function,
            bindings: HashMap::new(),
        }
    }
}

impl Bind for Method {
    fn bind(&self, bindings: HashMap<String, Value>) -> Self {
        let mut method = self.clone();

        bindings.into_iter().for_each(|(key, value)| {
            method.bindings.insert(key, value);
        });

        method
    }
}

impl Wrap for Method {
    fn wrap(self) -> Value {
        let callable = Callable::Method(self);

        Value::Callable(callable)
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Method {}]", self.function.name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Constructor {
    function: Function,
    bindings: HashMap<String, Value>,
}

impl fmt::Display for Constructor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // TODO this a simplification
        // It would be better to indicate the name of the class associated with it
        write!(f, "[Constructor]")
    }
}

impl Constructor {
    pub fn new(function: Function) -> Self {
        Self {
            function,
            bindings: HashMap::new(),
        }
    }
}

impl Bind for Constructor {
    fn bind(&self, bindings: HashMap<String, Value>) -> Self {
        let mut constructor = self.clone();

        bindings.into_iter().for_each(|(key, value)| {
            constructor.bindings.insert(key, value);
        });

        constructor
    }
}

impl Wrap for Constructor {
    fn wrap(self) -> Value {
        let callable = Callable::Constructor(self);

        Value::Callable(callable)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Callable {
    Class(Class),
    Function(Function),
    Method(Method),
    Constructor(Constructor),
}

impl Callable {
    pub fn call<W>(
        self,
        args: Vec<Value>,
        output: &mut W,
        right_paren: &Token,
    ) -> Result<Value, InterpreterError>
    where
        W: Write,
    {
        match self {
            Callable::Class(class) => {
                let class = Rc::new(class.clone());
                let instance = Instance::new(class);

                let init = instance.get_constructor();

                match init {
                    // Explicit constructor.
                    Some(Value::Callable(init)) => init.call(args, output, right_paren),
                    // Implicit constructor.
                    _ => {
                        Callable::check_arity(0, args.len(), right_paren)?;
                        Ok(Value::Instance(instance))
                    }
                }
            }
            Callable::Function(function) => {
                let self_ref = function.clone().wrap();

                let Function {
                    name,
                    params,
                    body,
                    decl_env,
                } = function;

                let call_env = Callable::call_env_from(decl_env);

                // Allow self-reference (without ref-cycles ✅) and hence recursion.
                Callable::self_ref(Rc::clone(&call_env), name.clone(), self_ref);

                // No bindings ❌.
                // Only methods and constructors have bindings.

                Callable::check_arity(params.len(), args.len(), right_paren)?;
                Callable::process_params(Rc::clone(&call_env), params, args);
                Callable::run(call_env, body, output)
            }
            Callable::Method(method) => {
                let Method { function, bindings } = method;
                let Function {
                    params,
                    body,
                    decl_env,
                    ..
                } = function;

                let call_env = Callable::call_env_from(decl_env);

                // No self-reference ❌.
                // Methods should only be accessed through `this` or `super`.

                Callable::process_bindings(Rc::clone(&call_env), bindings);
                Callable::check_arity(params.len(), args.len(), right_paren)?;
                Callable::process_params(Rc::clone(&call_env), params, args);
                Callable::run(call_env, body, output)
            }
            Callable::Constructor(constructor) => {
                let Constructor { function, bindings } = constructor;
                let Function {
                    params,
                    body,
                    decl_env,
                    ..
                } = function;

                let call_env = Callable::call_env_from(decl_env);

                // No self-reference ❌.
                // Same as methods, constructors should only be accessed through `this` or `super`.

                Callable::process_bindings(Rc::clone(&call_env), bindings);
                Callable::check_arity(params.len(), args.len(), right_paren)?;
                Callable::process_params(Rc::clone(&call_env), params, args);
                Callable::build(call_env, body, output)
            }
        }
    }

    fn check_arity(
        params_len: usize,
        args_len: usize,
        right_paren: &Token,
    ) -> Result<(), InterpreterError> {
        if params_len != args_len {
            return Err(InterpreterError {
                pos: right_paren.pos,
                kind: InterpreterErrorKind::ArityMismatch,
                what: format!(
                    "Params length ({params_len}) does not match arguments length ({args_len})"
                ),
            });
        }

        Ok(())
    }

    fn call_env_from(decl_env: Rc<RefCell<Environment>>) -> Rc<RefCell<Environment>> {
        let call_env = Environment::from(decl_env);
        let call_env = Rc::new(RefCell::new(call_env));

        call_env
    }

    fn self_ref(call_env: Rc<RefCell<Environment>>, name: String, self_ref: Value) {
        call_env.borrow_mut().define(name, self_ref);
    }

    fn process_bindings(call_env: Rc<RefCell<Environment>>, bindings: HashMap<String, Value>) {
        bindings.into_iter().for_each(|(key, value)| {
            call_env.borrow_mut().define(key, value);
        });
    }

    fn process_params(call_env: Rc<RefCell<Environment>>, params: Vec<String>, args: Vec<Value>) {
        params.into_iter().zip(args).for_each(|(param, arg)| {
            call_env.borrow_mut().define(param, arg);
        });
    }

    fn run<W>(
        call_env: Rc<RefCell<Environment>>,
        body: Vec<Stmt>,
        output: &mut W,
    ) -> Result<Value, InterpreterError>
    where
        W: Write,
    {
        for stmt in body {
            let Some(Jump {
                kind: JumpKind::Return,
                value: jump_value,
            }) = stmt.interpret(Rc::clone(&call_env), output)?
            else {
                continue;
            };

            match jump_value {
                JumpValue::None => {
                    return Ok(Value::Nil);
                }
                JumpValue::LiteralValue(value) => {
                    return Ok(value);
                }
            };
        }

        Ok(Value::Nil)
    }

    fn build<W>(
        call_env: Rc<RefCell<Environment>>,
        body: Vec<Stmt>,
        output: &mut W,
    ) -> Result<Value, InterpreterError>
    where
        W: Write,
    {
        for stmt in body {
            let Some(Jump {
                kind: JumpKind::Return,
                value: jump_value,
            }) = stmt.interpret(Rc::clone(&call_env), output)?
            else {
                continue;
            };

            match jump_value {
                JumpValue::None => {
                    break;
                }
                JumpValue::LiteralValue(value) => match value {
                    Value::Instance(instance) => {
                        return Ok(Value::Instance(instance));
                    }
                    _ => {
                        let Stmt::Return { keyword, .. } = stmt else {
                            panic!(
                                "Jump of kind Return should originate only in a Return statement"
                            );
                        };

                        return Err(InterpreterError {
                            pos: keyword.pos,
                            kind: InterpreterErrorKind::InvalidConstructorReturnValue,
                            what: format!(
                                "Value \"{value}\" cannot be returned from a constructor"
                            ),
                        });
                    }
                },
            };
        }

        let instance = call_env
            .borrow()
            .get("this")
            .expect("\"this\" should be part of the bindings attached to the call environment");

        Ok(instance)
    }
}

impl fmt::Display for Callable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Callable::Class(class) => fmt::Display::fmt(class, f),
            Callable::Method(method) => fmt::Display::fmt(method, f),
            Callable::Function(function) => fmt::Display::fmt(function, f),
            Callable::Constructor(constructor) => fmt::Display::fmt(constructor, f),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        expr::{Expr, Literal},
        token::{Token, TokenKind, TokenValue},
    };

    use super::*;

    #[test]
    fn class() {
        let name = "TestClass".to_string();
        let methods = HashMap::from([(
            "testMethod".to_string(),
            Method::new(Function::new(
                "testMethod".to_string(),
                vec![],
                vec![],
                Rc::new(RefCell::new(Environment::init())),
            )),
        )]);
        let constructor = Some(Constructor::new(Function::new(
            "init".to_string(),
            vec![],
            vec![],
            Rc::new(RefCell::new(Environment::init())),
        )));
        let superclass = Some(Box::new(Class {
            name: "TestSuperclass".to_string(),
            methods: HashMap::new(),
            constructor: None,
            superclass: None,
        }));

        let class = Class::new(
            name.clone(),
            methods.clone(),
            constructor.clone(),
            superclass.clone(),
        );
        let expected_class = Class {
            name,
            methods,
            constructor,
            superclass,
        };

        assert!(class.has_superclass());
        assert_eq!(class, expected_class);
    }

    #[test]
    fn instance() {
        let name = "TestClass".to_string();
        let methods = HashMap::from([(
            "testMethod".to_string(),
            Method::new(Function::new(
                "testMethod".to_string(),
                vec![],
                vec![],
                Rc::new(RefCell::new(Environment::init())),
            )),
        )]);
        let constructor = Some(Constructor::new(Function::new(
            "init".to_string(),
            vec![],
            vec![],
            Rc::new(RefCell::new(Environment::init())),
        )));
        let superclass = Some(Box::new(Class {
            name: "TestSuperclass".to_string(),
            methods: HashMap::from([(
                "testSuperMethod".to_string(),
                Method::new(Function::new(
                    "testSuperMethod".to_string(),
                    vec![],
                    vec![],
                    Rc::new(RefCell::new(Environment::init())),
                )),
            )]),
            constructor: Some(Constructor::new(Function::new(
                "init".to_string(),
                vec!["testInitParam".to_string()],
                vec![],
                Rc::new(RefCell::new(Environment::init())),
            ))),
            superclass: None,
        }));

        let class = Class::new(
            name.clone(),
            methods.clone(),
            constructor.clone(),
            superclass.clone(),
        );

        let mut instance = Instance::new(Rc::new(class.clone()));
        let expected_instance = Instance {
            class: Rc::new(class.clone()),
            fields: Rc::new(RefCell::new(HashMap::new())),
        };

        assert_eq!(instance, expected_instance);

        instance.set_field("testField".to_string(), Value::Number(3.0));

        let property = instance.get_property("testField").unwrap();
        let expected_property = Value::Number(3.0);

        assert_eq!(property, expected_property);

        let method = instance.get_property("testMethod").unwrap();
        let Value::Callable(Callable::Method(method)) = method else {
            panic!("should have retrieved a callable method value");
        };
        let expected_method = Method {
            function: Function::new(
                "testMethod".to_string(),
                vec![],
                vec![],
                Rc::new(RefCell::new(Environment::init())),
            ),
            bindings: HashMap::from([
                ("this".to_string(), Value::Instance(instance.clone())),
                (
                    "TestClass".to_string(),
                    Value::Callable(Callable::Class(class.clone())),
                ),
            ]),
        };

        assert_eq!(method, expected_method);

        let constructor = instance.get_property("init").unwrap();
        let Value::Callable(Callable::Constructor(constructor)) = constructor else {
            panic!("should have retrieved a callable constructor value");
        };
        let expected_constructor = Constructor {
            function: Function::new(
                "init".to_string(),
                vec![],
                vec![],
                Rc::new(RefCell::new(Environment::init())),
            ),
            bindings: HashMap::from([
                ("this".to_string(), Value::Instance(instance.clone())),
                (
                    "TestClass".to_string(),
                    Value::Callable(Callable::Class(class.clone())),
                ),
            ]),
        };

        assert_eq!(constructor, expected_constructor);

        let super_method = instance.get_super("testSuperMethod").unwrap();
        let Value::Callable(Callable::Method(super_method)) = super_method else {
            panic!("should have retrieved a callable method value");
        };
        let expected_super_method = Method {
            function: Function::new(
                "testSuperMethod".to_string(),
                vec![],
                vec![],
                Rc::new(RefCell::new(Environment::init())),
            ),
            bindings: HashMap::from([
                ("this".to_string(), Value::Instance(instance.clone())),
                (
                    "TestSuperclass".to_string(),
                    Value::Callable(Callable::Class(
                        superclass.as_ref().unwrap().deref().clone(),
                    )),
                ),
            ]),
        };

        assert_eq!(super_method, expected_super_method);

        let super_constructor = instance.get_super("init").unwrap();
        let Value::Callable(Callable::Constructor(super_constructor)) = super_constructor else {
            panic!("should have retrieved a callable constructor value");
        };
        let expected_super_constructor = Constructor {
            function: Function::new(
                "init".to_string(),
                vec!["testInitParam".to_string()],
                vec![],
                Rc::new(RefCell::new(Environment::init())),
            ),
            bindings: HashMap::from([
                ("this".to_string(), Value::Instance(instance.clone())),
                (
                    "TestSuperclass".to_string(),
                    Value::Callable(Callable::Class(
                        superclass.as_ref().unwrap().deref().clone(),
                    )),
                ),
            ]),
        };

        assert_eq!(super_constructor, expected_super_constructor);
    }

    #[test]
    fn function() {
        let function = Function::new(
            "testFunction".to_string(),
            vec!["testParam".to_string()],
            vec![Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }],
            Rc::new(RefCell::new(Environment::init())),
        );
        let expected_function = Function {
            name: "testFunction".to_string(),
            params: vec!["testParam".to_string()],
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
            decl_env: Rc::new(RefCell::new(Environment::init())),
        };

        assert_eq!(function, expected_function);
    }

    #[test]
    fn method() {
        let method = Method::new(Function::new(
            "testMethod".to_string(),
            vec!["testParam".to_string()],
            vec![Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }],
            Rc::new(RefCell::new(Environment::init())),
        ));
        let expected_method = Method {
            function: Function::new(
                "testMethod".to_string(),
                vec!["testParam".to_string()],
                vec![Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Literal {
                        literal: Literal::Number(3.0),
                    },
                }],
                Rc::new(RefCell::new(Environment::init())),
            ),
            bindings: HashMap::new(),
        };

        assert_eq!(method, expected_method);
    }

    #[test]
    fn constructor() {
        let constructor = Constructor::new(Function::new(
            "init".to_string(),
            vec!["testParam".to_string()],
            vec![Stmt::Print {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Print,
                    value: TokenValue::None,
                },
                expression: Expr::Literal {
                    literal: Literal::Number(3.0),
                },
            }],
            Rc::new(RefCell::new(Environment::init())),
        ));
        let expected_constructor = Constructor {
            function: Function::new(
                "init".to_string(),
                vec!["testParam".to_string()],
                vec![Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Literal {
                        literal: Literal::Number(3.0),
                    },
                }],
                Rc::new(RefCell::new(Environment::init())),
            ),
            bindings: HashMap::new(),
        };

        assert_eq!(constructor, expected_constructor);
    }

    #[test]
    fn class_call() {
        let class = Class::new("TestClass".to_string(), HashMap::new(), None, None);

        let callable = Callable::Class(class.clone());

        let value = callable
            .call(
                vec![],
                &mut Vec::<u8>::new(),
                &Token {
                    pos: 0,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None,
                },
            )
            .unwrap();
        let expected_value = Value::Instance(Instance::new(Rc::new(class.clone())));

        assert_eq!(value, expected_value);

        let class = Class::new(
            "TestClass".to_string(),
            HashMap::new(),
            Some(Constructor::new(Function::new(
                "init".to_string(),
                vec![],
                vec![Stmt::Return {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Return,
                        value: TokenValue::None,
                    },
                    value: Some(Expr::This {
                        keyword: Token {
                            pos: 0,
                            kind: TokenKind::This,
                            value: TokenValue::None,
                        },
                    }),
                }],
                Rc::new(RefCell::new(Environment::init())),
            ))),
            None,
        );

        let callable = Callable::Class(class.clone());

        let value = callable
            .call(
                vec![],
                &mut Vec::<u8>::new(),
                &Token {
                    pos: 0,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None,
                },
            )
            .unwrap();
        let expected_value = Value::Instance(Instance::new(Rc::new(class.clone())));

        assert_eq!(value, expected_value);
    }

    #[test]
    fn function_call() {
        let mut global_env = Environment::init();
        global_env.define("g".to_string(), Value::True);

        let decl_env = Rc::new(RefCell::new(Environment::snapshot_from(&global_env)));
        let function = Function::new(
            "testFunction".to_string(),
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            vec![
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("testFunction".to_string()),
                        },
                    },
                },
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("a".to_string()),
                        },
                    },
                },
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("b".to_string()),
                        },
                    },
                },
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("c".to_string()),
                        },
                    },
                },
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("g".to_string()),
                        },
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
                        literal: Literal::String("should_not_be_printed".to_string()),
                    },
                },
            ],
            Rc::clone(&decl_env),
        );

        let callable = Callable::Function(function);

        let args = vec![Value::Number(1.0), Value::Number(2.0), Value::Number(3.0)];
        let mut output = Vec::<u8>::new();

        let value = callable
            .call(
                args,
                &mut output,
                &Token {
                    pos: 0,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None,
                },
            )
            .unwrap();
        let expected_value = Value::Number(3.0);

        assert_eq!(value, expected_value);

        let output = str::from_utf8(&output).unwrap();
        let expected_output = "[Function testFunction]\n1\n2\n3\nTrue\n";

        assert_eq!(output, expected_output);

        assert!(decl_env.borrow().get("testFunction").is_none());

        let callable = Callable::Function(Function::new(
            "testFunction".to_string(),
            vec![],
            vec![Stmt::Return {
                keyword: Token {
                    pos: 0,
                    kind: TokenKind::Return,
                    value: TokenValue::None,
                },
                value: None,
            }],
            Rc::new(RefCell::new(Environment::init())),
        ));

        let value = callable
            .call(
                vec![],
                &mut Vec::<u8>::new(),
                &Token {
                    pos: 0,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None,
                },
            )
            .unwrap();
        let expected_value = Value::Nil;

        assert_eq!(value, expected_value);

        let callable = Callable::Function(Function::new(
            "testFunction".to_string(),
            vec![],
            vec![],
            Rc::new(RefCell::new(Environment::init())),
        ));

        let value = callable
            .call(
                vec![],
                &mut Vec::<u8>::new(),
                &Token {
                    pos: 0,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None,
                },
            )
            .unwrap();
        let expected_value = Value::Nil;

        assert_eq!(value, expected_value);
    }

    #[test]
    fn method_call() {
        let global_env = Environment::init();
        let decl_env = Rc::new(RefCell::new(Environment::snapshot_from(&global_env)));
        let function = Function::new(
            "testMethod".to_string(),
            vec!["a".to_string()],
            vec![
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("a".to_string()),
                        },
                    },
                },
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("b".to_string()),
                        },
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
                        literal: Literal::String("should_not_be_printed".to_string()),
                    },
                },
            ],
            Rc::clone(&decl_env),
        );

        let bindings =
            HashMap::from([("b".to_string(), Value::String("some_binding".to_string()))]);

        let method = Method { function, bindings };

        let callable = Callable::Method(method);

        let args = vec![Value::Number(1.0)];
        let mut output = Vec::<u8>::new();

        let value = callable
            .call(
                args,
                &mut output,
                &Token {
                    pos: 0,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None,
                },
            )
            .unwrap();
        let expected_value = Value::Number(3.0);

        assert_eq!(value, expected_value);

        let output = str::from_utf8(&output).unwrap();
        let expected_output = "1\nsome_binding\n";

        assert_eq!(output, expected_output);

        assert!(decl_env.borrow().get("testMethod").is_none());
    }

    #[test]
    fn constructor_call() {
        let global_env = Environment::init();
        let decl_env = Rc::new(RefCell::new(Environment::snapshot_from(&global_env)));
        let function = Function::new(
            "init".to_string(),
            vec!["a".to_string()],
            vec![
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("a".to_string()),
                        },
                    },
                },
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Variable {
                        name: Token {
                            pos: 0,
                            kind: TokenKind::Identifier,
                            value: TokenValue::Identifier("b".to_string()),
                        },
                    },
                },
                Stmt::Return {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Return,
                        value: TokenValue::None,
                    },
                    value: None,
                },
                Stmt::Print {
                    keyword: Token {
                        pos: 0,
                        kind: TokenKind::Print,
                        value: TokenValue::None,
                    },
                    expression: Expr::Literal {
                        literal: Literal::String("should_not_be_printed".to_string()),
                    },
                },
            ],
            Rc::clone(&decl_env),
        );

        let bindings = HashMap::from([
            ("b".to_string(), Value::String("some_binding".to_string())),
            (
                "this".to_string(),
                Value::String("fake_instance".to_string()),
            ),
        ]);

        let constructor = Constructor { function, bindings };

        let callable = Callable::Constructor(constructor);

        let args = vec![Value::Number(1.0)];
        let mut output = Vec::<u8>::new();

        let value = callable
            .call(
                args,
                &mut output,
                &Token {
                    pos: 0,
                    kind: TokenKind::RightParen,
                    value: TokenValue::None,
                },
            )
            .unwrap();
        let expected_value = Value::String("fake_instance".to_string());

        assert_eq!(value, expected_value);

        let output = str::from_utf8(&output).unwrap();
        let expected_output = "1\nsome_binding\n";

        assert_eq!(output, expected_output);

        assert!(decl_env.borrow().get("init").is_none());
    }
}
